//! mpvの状態の監視と、待たないコマンド送信。
//!
//! 描画スレッドが通常のmpv APIの応答を待つと、描画を待つmpv本体と互いに止まる
//! （render.h の Threading を参照）。状態は別スレッドで受け取り、操作は非同期で送る。
use libmpv2::events::{Event, PropertyData};
use libmpv2::{Format, Mpv};
use std::ffi::{CString, c_char};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

#[derive(Clone, Copy, Debug)]
pub(super) struct Snapshot {
    pub width: i64,
    pub height: i64,
    pub time_pos: f64,
    pub duration: f64,
    pub idle: bool,
    pub paused: bool,
    pub eof_reached: bool,
    pub muted: bool,
    /// ファイルの読み込みが完了した回数
    pub loads: u64,
    /// mpv側の値（0〜100）
    pub volume: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AudioTrack {
    /// mpvの`aid`に指定する番号
    pub id: i64,
    pub title: Option<String>,
    pub lang: Option<String>,
    pub selected: bool,
}

fn parse_audio_tracks(json: &str) -> Vec<AudioTrack> {
    #[derive(serde::Deserialize)]
    struct Track {
        id: i64,
        #[serde(rename = "type")]
        kind: String,
        title: Option<String>,
        lang: Option<String>,
        #[serde(default)]
        selected: bool,
    }

    serde_json::from_str::<Vec<Track>>(json)
        .unwrap_or_else(|e| {
            log::warn!("failed to parse track-list: {e}");
            Vec::new()
        })
        .into_iter()
        .filter(|track| track.kind == "audio")
        .map(|track| AudioTrack {
            id: track.id,
            title: track.title,
            lang: track.lang,
            selected: track.selected,
        })
        .collect()
}

#[derive(Clone)]
pub(super) struct PlayerState {
    snapshot: Arc<Mutex<Snapshot>>,
    audio_tracks: Arc<Mutex<Vec<AudioTrack>>>,
}

impl PlayerState {
    pub(super) fn watch(mpv: &Mpv, volume: f64) -> libmpv2::Result<Self> {
        let client = mpv.create_client(Some("state"))?;
        for (id, (name, format)) in [
            ("width", Format::Int64),
            ("height", Format::Int64),
            ("time-pos", Format::Double),
            ("duration", Format::Double),
            ("idle-active", Format::Flag),
            ("pause", Format::Flag),
            ("eof-reached", Format::Flag),
            ("mute", Format::Flag),
            ("volume", Format::Double),
            ("track-list", Format::String),
        ]
        .into_iter()
        .enumerate()
        {
            client.observe_property(name, format, id as u64)?;
        }

        let snapshot = Arc::new(Mutex::new(Snapshot {
            width: 0,
            height: 0,
            time_pos: 0.0,
            duration: 0.0,
            idle: true,
            paused: false,
            eof_reached: false,
            muted: false,
            loads: 0,
            volume,
        }));
        let state = Self {
            snapshot,
            audio_tracks: Arc::default(),
        };
        let shared = state.clone();
        std::thread::Builder::new()
            .name("mpv-state".into())
            .spawn(move || {
                loop {
                    match client.wait_event(-1.0) {
                        Some(Ok(Event::Shutdown)) => break,
                        Some(Ok(Event::FileLoaded)) => shared.lock().loads += 1,
                        Some(Ok(Event::PropertyChange { name, change, .. })) => {
                            if let ("track-list", PropertyData::Str(json)) = (name, &change) {
                                let tracks = parse_audio_tracks(json);
                                *shared
                                    .audio_tracks
                                    .lock()
                                    .unwrap_or_else(PoisonError::into_inner) = tracks;
                            } else {
                                shared.lock().apply(name, change);
                            }
                        }
                        Some(Err(e)) => log::debug!("mpv event error: {e}"),
                        _ => (),
                    }
                }
            })
            .expect("failed to spawn mpv state thread");
        Ok(state)
    }

    pub(super) fn lock(&self) -> MutexGuard<'_, Snapshot> {
        self.snapshot.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn audio_tracks(&self) -> Vec<AudioTrack> {
        self.audio_tracks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Snapshot {
    /// 値が一時的に取れない場合（読み込み直しなど）は、前の値を保つ。
    fn apply(&mut self, name: &str, change: PropertyData<'_>) {
        match (name, change) {
            ("width", PropertyData::Int64(v)) => self.width = v,
            ("height", PropertyData::Int64(v)) => self.height = v,
            ("time-pos", PropertyData::Double(v)) => self.time_pos = v,
            ("duration", PropertyData::Double(v)) => self.duration = v,
            ("volume", PropertyData::Double(v)) => self.volume = v,
            ("pause", PropertyData::Flag(v)) => self.paused = v,
            ("eof-reached", PropertyData::Flag(v)) => self.eof_reached = v,
            ("mute", PropertyData::Flag(v)) => self.muted = v,
            ("idle-active", PropertyData::Flag(v)) => {
                self.idle = v;
                if v {
                    self.time_pos = 0.0;
                    self.duration = 0.0;
                }
            }
            _ => (),
        }
    }
}

/// コマンドを送り、完了を待たずに戻る。送れたかどうかを返す。
pub(super) fn send(mpv: &Mpv, args: &[&str]) -> bool {
    let Ok(args) = args
        .iter()
        .map(|arg| CString::new(*arg))
        .collect::<Result<Vec<_>, _>>()
    else {
        return false;
    };
    let mut pointers: Vec<*const c_char> = args
        .iter()
        .map(|arg| arg.as_ptr())
        .chain([std::ptr::null()])
        .collect();
    // SAFETY: mpv copies the NULL-terminated argument list before returning.
    let code =
        unsafe { libmpv2_sys::mpv_command_async(mpv.ctx.as_ptr(), 0, pointers.as_mut_ptr()) };
    if code < 0 {
        log::warn!("failed to send mpv command (code {code})");
    }
    code >= 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_audio_tracks() {
        let json = r#"[{"id":1,"type":"video"},{"id":1,"type":"audio","lang":"jpn"},
            {"id":2,"type":"audio","title":"Mic","selected":true}]"#;
        let tracks = parse_audio_tracks(json);
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].lang.as_deref(), Some("jpn"));
        assert!(tracks[1].selected);
    }
}
