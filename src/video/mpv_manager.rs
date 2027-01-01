use super::player_state::{AudioTrack, PlayerState, send};
use super::recording_duration::RecordingDuration;
use super::recording_seek::{RecordingSeek, Seek};
use crate::config::AppConfig;
use crate::video::render_context::GpuRenderContext;
use crate::video::render_context::MpvError;
use libmpv2::Mpv;
use std::ffi::{CStr, c_void};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{self, Receiver, Sender};

const INIT_W: u32 = 1920;
const INIT_H: u32 = 1080;

// ---------------------------------------------------------------------------
// Error type
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub enum ManagerError {
    MpvInit(String),
    RenderContext(MpvError),
}

impl std::fmt::Display for ManagerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ManagerError::MpvInit(msg) => write!(f, "mpv init failed: {msg}"),
            ManagerError::RenderContext(e) => write!(f, "render context failed: {e}"),
        }
    }
}

impl std::error::Error for ManagerError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ManagerError::RenderContext(e) => Some(e),
            _ => None,
        }
    }
}

impl From<MpvError> for ManagerError {
    fn from(e: MpvError) -> Self {
        ManagerError::RenderContext(e)
    }
}

#[derive(Debug)]
pub enum MpvCommand {
    LoadFile(String),
    Seek(f64),
    SetVolume(u32),
    SetPause(bool),
    TogglePause,
    SetMute(bool),
    ToggleMute,
}

pub struct MpvManager {
    pub render_ctx: GpuRenderContext,
    pub mpv: Arc<Mpv>,
    state: PlayerState,

    cmd_tx: Sender<MpvCommand>,
    cmd_rx: Receiver<MpvCommand>,

    vid_w: u32,
    vid_h: u32,

    pub marker_time: f64,
    pub duration: f64,
    pub current_time: f64,
    recording: Option<RecordingDuration>,
    recording_seek: RecordingSeek,

    pub is_loaded: bool,
    pub is_playing: bool,
    pub is_muted: bool,
    pub volume: u32,
}

impl MpvManager {
    pub fn new(
        get_proc_address: &dyn Fn(&CStr) -> *const c_void,
        config: &AppConfig,
    ) -> Result<Self, ManagerError> {
        let mpv = Arc::new(
            Mpv::with_initializer(|init| {
                init.set_property("vo", "libmpv")?;
                init.set_property("hwdec", "no")?;
                init.set_property("volume-max", "100")?;
                init.set_property("keep-open", "yes")?;
                Ok(())
            })
            .expect("mpv initialize failed"),
        );

        let frame_ready = Arc::new(AtomicBool::new(false));

        let render_ctx = GpuRenderContext::new(
            &mpv,
            Arc::clone(&frame_ready),
            get_proc_address,
            INIT_W,
            INIT_H,
        )
        .expect("gpu render context created failed");

        let volume = Self::ui_to_mpv_vol(config.volume);
        mpv.set_property("volume", volume).ok();
        let state =
            PlayerState::watch(&mpv, volume).map_err(|e| ManagerError::MpvInit(e.to_string()))?;

        let (cmd_tx, cmd_rx) = mpsc::channel();
        let recording_seek = RecordingSeek::new(Arc::clone(&mpv));

        Ok(Self {
            mpv,
            state,
            render_ctx,
            cmd_tx,
            cmd_rx,
            vid_w: INIT_W,
            vid_h: INIT_H,
            marker_time: 0.0,
            duration: 0.0,
            current_time: 0.0,
            recording: None,
            recording_seek,
            is_loaded: false,
            is_playing: false,
            is_muted: false,
            volume: config.volume,
        })
    }

    // ── command channel ──────────────────────────────────────────────────

    pub fn sender(&self) -> Sender<MpvCommand> {
        self.cmd_tx.clone()
    }

    // ── direct api ──────────────────────────────────────────────────────────

    pub fn load_file(&mut self, path: &str) {
        if path.is_empty() {
            return;
        }
        self.recording_seek.reset();

        let at_eof = {
            let mut state = self.state.lock();
            state.time_pos = 0.0;
            state.duration = 0.0;
            std::mem::take(&mut state.eof_reached)
        };
        if at_eof {
            send(&self.mpv, &["set", "pause", "no"]);
        }

        self.recording = None;
        self.duration = 0.0;
        // 前のファイルで選んだ音声トラックは引き継がない
        send(&self.mpv, &["set", "aid", "auto"]);
        let local_mkv = std::path::Path::new(path)
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("mkv"))
            && !path.contains("://");
        let sent = send(&self.mpv, &["loadfile", path, "replace", "0", "start=0"]);
        if sent && local_mkv {
            self.recording = Some(RecordingDuration::watch(path.into()));
        }
    }

    pub fn close_file(&mut self) {
        self.recording_seek.reset();
        self.recording = None;
        self.duration = 0.0;
        send(&self.mpv, &["stop"]);
    }

    pub fn seek(&self, secs: f64) {
        if let Some(recording) = &self.recording {
            let current = self.state.lock().time_pos;
            self.recording_seek
                .submit(recording.path().clone(), Seek::Relative(secs), current);
            return;
        }
        let s = secs.to_string();
        send(&self.mpv, &["seek", &s, "relative+exact"]);
    }

    pub fn seek_absolute(&self, secs: f64) {
        // 完了前に、つまみが元の位置へ一瞬戻らないようにする
        self.state.lock().time_pos = secs.max(0.0);
        if let Some(recording) = &self.recording {
            self.recording_seek.submit(
                recording.path().clone(),
                Seek::Exact(secs),
                self.current_time,
            );
            return;
        }
        let s = secs.to_string();
        send(&self.mpv, &["seek", &s, "absolute+exact"]);
    }

    pub fn seek_keyframes(&self, secs: f64) {
        if let Some(recording) = &self.recording {
            self.recording_seek.submit(
                recording.path().clone(),
                Seek::Keyframes(secs),
                self.current_time,
            );
            return;
        }
        let s = secs.to_string();
        send(&self.mpv, &["seek", &s, "absolute+keyframes+exact"]);
    }

    pub fn seek_start(&mut self) {
        self.seek_absolute(0.0);
    }

    pub fn seek_end(&mut self) {
        if self.duration > 0.0 {
            self.seek_absolute((self.duration - 0.1).max(0.0));
        }
    }

    pub fn toggle_pause(&self) {
        if self.state.lock().eof_reached {
            send(&self.mpv, &["seek", "0", "absolute"]);
            send(&self.mpv, &["set", "pause", "no"]);
        } else {
            send(&self.mpv, &["cycle", "pause"]);
        }
    }

    pub fn set_pause(&self, paused: bool) {
        send(&self.mpv, &["set", "pause", Self::yes_no(paused)]);
    }

    pub fn get_volume(&self) -> u32 {
        Self::mpv_to_ui_vol(self.state.lock().volume)
    }

    pub fn set_volume(&self, vol: u32) {
        let volume = Self::ui_to_mpv_vol(vol);
        self.state.lock().volume = volume;
        send(&self.mpv, &["set", "volume", &volume.to_string()]);
    }

    pub fn toggle_mute(&mut self) {
        let muted = !self.state.lock().muted;
        self.set_mute(muted);
        self.is_muted = muted;
    }

    pub fn frame_step(&self) {
        if self.state.lock().paused {
            send(&self.mpv, &["frame-step"]);
        }
    }

    pub fn frame_back_step(&self) {
        let was_playing = !self.state.lock().paused;
        send(&self.mpv, &["frame-back-step"]);
        if was_playing {
            send(&self.mpv, &["set", "pause", "no"]);
        }
    }

    pub fn load_count(&self) -> u64 {
        self.state.lock().loads
    }

    pub fn audio_tracks(&self) -> Vec<AudioTrack> {
        self.state.audio_tracks()
    }

    pub fn select_audio_track(&self, id: i64) {
        send(&self.mpv, &["set", "aid", &id.to_string()]);
    }

    pub fn set_mute(&self, muted: bool) {
        self.state.lock().muted = muted;
        send(&self.mpv, &["set", "mute", Self::yes_no(muted)]);
    }

    // ── Get state ──────────────────────────────────────────────────────────────

    /// sync current state
    fn sync_state(&mut self) {
        if self.recording_seek.take_source_changed()
            && let Some(recording) = &self.recording
        {
            self.recording = Some(RecordingDuration::watch(recording.path().clone()));
        }
        let state = *self.state.lock();
        self.is_loaded = !state.idle;
        self.current_time = state.time_pos;
        self.duration = state.duration;
        if self.is_loaded {
            if let Some(recording) = &mut self.recording {
                self.duration = self.duration.max(recording.latest());
            }
        }
        self.is_playing = !state.paused;
        self.is_muted = state.muted;
        self.volume = Self::mpv_to_ui_vol(state.volume);
    }

    /// Get current video size
    pub fn video_size(&self) -> egui::Vec2 {
        egui::Vec2::new(self.vid_w as f32, self.vid_h as f32)
    }

    pub fn update_frame(&mut self) {
        self.drain_events();
        self.sync_video_size();
        self.sync_state();
        self.render_ctx.render_frame();
    }

    /// The OpenGL texture ID that holds the latest rendered video frame.
    pub fn video_texture_id(&self) -> u32 {
        self.render_ctx.fbo_tex
    }

    /// Returns a reference to the shared frame-ready flag.
    pub fn frame_ready(&self) -> &Arc<AtomicBool> {
        &self.render_ctx.frame_ready()
    }

    // ── Private ──────────────────────────────────────────────────────────

    fn yes_no(value: bool) -> &'static str {
        if value { "yes" } else { "no" }
    }

    fn ui_to_mpv_vol(ui_vol: u32) -> f64 {
        ((ui_vol as f64 / 100.0).sqrt() * 100.0).min(100.0)
    }

    fn mpv_to_ui_vol(mpv_vol: f64) -> u32 {
        ((mpv_vol / 100.0).powi(2) * 100.0).round() as u32
    }
    
    fn drain_events(&self) {
        while let Some(event) = self.mpv.wait_event(0.0) {
            if let Err(e) = event {
                log::warn!("mpv event error: {e}");
            }
        }
    }

    /// Process commands
    fn drain_commands(&mut self) {
        while let Ok(cmd) = self.cmd_rx.try_recv() {
            match cmd {
                MpvCommand::LoadFile(path) => self.load_file(&path),
                MpvCommand::Seek(secs) => self.seek(secs),
                MpvCommand::SetVolume(v) => self.set_volume(v),
                MpvCommand::SetPause(p) => self.set_pause(p),
                MpvCommand::TogglePause => self.toggle_pause(),
                MpvCommand::SetMute(m) => self.set_mute(m),
                MpvCommand::ToggleMute => self.toggle_mute(),
            }
        }
    }

    /// Resize the render context to match the video's reported dimensions.
    fn sync_video_size(&mut self) {
        let (w, h) = {
            let state = self.state.lock();
            (state.width, state.height)
        };

        // Guard against degenerate sizes (e.g. during seek or before first frame).
        if w > 0 && h > 0 {
            self.render_ctx.resize(w as u32, h as u32);
            self.vid_w = w as u32;
            self.vid_h = h as u32;
        }
    }
}
