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
    /// mpv側の値（0〜100）
    pub volume: f64,
}

#[derive(Clone)]
pub(super) struct PlayerState(Arc<Mutex<Snapshot>>);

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
        ]
        .into_iter()
        .enumerate()
        {
            client.observe_property(name, format, id as u64)?;
        }

        let state = Self(Arc::new(Mutex::new(Snapshot {
            width: 0,
            height: 0,
            time_pos: 0.0,
            duration: 0.0,
            idle: true,
            paused: false,
            eof_reached: false,
            muted: false,
            volume,
        })));
        let shared = state.clone();
        std::thread::Builder::new()
            .name("mpv-state".into())
            .spawn(move || {
                loop {
                    match client.wait_event(-1.0) {
                        Some(Ok(Event::Shutdown)) => break,
                        Some(Ok(Event::PropertyChange { name, change, .. })) => {
                            shared.lock().apply(name, change);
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
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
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
    unsafe { libmpv2_sys::mpv_command_async(mpv.ctx.as_ptr(), 0, pointers.as_mut_ptr()) >= 0 }
}
