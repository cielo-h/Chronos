use crate::config::HotkeyConfig;
use egui_phosphor::regular;

const ACTIONS: &[(&str, &str)] = &[
    ("play_pause", "再生/一時停止"),
    ("seek_backward", "5秒戻る"),
    ("seek_forward", "5秒進む"),
    ("seek_start", "先頭に戻る"),
    ("seek_end", "末尾に移動"),
    ("frame_step", "1フレーム進む"),
    ("frame_back_step", "1フレーム戻る"),
    ("seek_marker", "始点に移動"),
    ("mute", "ミュート"),
    ("bookmark", "ブックマークを追加"),
    ("zoom_quarter", "表示倍率 25%（Altと併用）"),
    ("zoom_half", "表示倍率 50%（Altと併用）"),
    ("zoom_original", "表示倍率 100%（Altと併用）"),
    ("zoom_double", "表示倍率 200%（Altと併用）"),
];

pub fn key_label(key: egui::Key) -> String {
    match key {
        egui::Key::ArrowLeft => regular::ARROW_LEFT.to_string(),
        egui::Key::ArrowRight => regular::ARROW_RIGHT.to_string(),
        egui::Key::ArrowUp => regular::ARROW_UP.to_string(),
        egui::Key::ArrowDown => regular::ARROW_DOWN.to_string(),
        _ => key.symbol_or_name().to_string(),
    }
}

#[derive(Default)]
pub struct ConfigWindow {
    pub open: bool,
    pub capturing: Option<String>,
    conflict: Option<ConflictState>,
}

struct ConflictState {
    action: String,
    key: egui::Key,
    conflicting: String,
}

fn get_key(hotkeys: &HotkeyConfig, action: &str) -> egui::Key {
    match action {
        "play_pause" => hotkeys.play_pause,
        "seek_backward" => hotkeys.seek_backward,
        "seek_forward" => hotkeys.seek_forward,
        "seek_start" => hotkeys.seek_start,
        "seek_end" => hotkeys.seek_end,
        "frame_step" => hotkeys.frame_step,
        "frame_back_step" => hotkeys.frame_back_step,
        "seek_marker" => hotkeys.seek_marker,
        "bookmark" => hotkeys.bookmark,
        "mute" => hotkeys.mute,
        "zoom_quarter" => hotkeys.zoom_quarter,
        "zoom_half" => hotkeys.zoom_half,
        "zoom_original" => hotkeys.zoom_original,
        "zoom_double" => hotkeys.zoom_double,
        _ => egui::Key::Space,
    }
}

fn set_key(hotkeys: &mut HotkeyConfig, action: &str, key: egui::Key) {
    match action {
        "play_pause" => hotkeys.play_pause = key,
        "seek_backward" => hotkeys.seek_backward = key,
        "seek_forward" => hotkeys.seek_forward = key,
        "seek_start" => hotkeys.seek_start = key,
        "seek_end" => hotkeys.seek_end = key,
        "frame_step" => hotkeys.frame_step = key,
        "frame_back_step" => hotkeys.frame_back_step = key,
        "seek_marker" => hotkeys.seek_marker = key,
        "bookmark" => hotkeys.bookmark = key,
        "mute" => hotkeys.mute = key,
        "zoom_quarter" => hotkeys.zoom_quarter = key,
        "zoom_half" => hotkeys.zoom_half = key,
        "zoom_original" => hotkeys.zoom_original = key,
        "zoom_double" => hotkeys.zoom_double = key,
        _ => {}
    }
}

fn find_conflict<'a>(hotkeys: &HotkeyConfig, action: &str, key: egui::Key) -> Option<String> {
    ACTIONS
        .iter()
        .find_map(|(id, _)| (*id != action && get_key(hotkeys, id) == key).then(|| id.to_string()))
}

// ── UI ───────────────────────────────────────────────────────────────────────

impl ConfigWindow {
    pub fn show(&mut self, ctx: &mut egui::Ui, hotkeys: &mut HotkeyConfig) {
        if !self.open {
            return;
        }

        self.handle_capture(ctx, hotkeys);
        self.show_settings_window(ctx, hotkeys);
    }

    fn handle_capture(&mut self, ctx: &mut egui::Ui, hotkeys: &mut HotkeyConfig) {
        if self.capturing.is_none() {
            return;
        }

        let pressed = ctx.input(|i| {
            i.events.iter().find_map(|e| {
                if let egui::Event::Key {
                    key, pressed: true, ..
                } = e
                {
                    return Some((*key != egui::Key::Escape).then_some(*key));
                }
                None
            })
        });

        let Some(maybe_key) = pressed else { return };
        let action = self.capturing.take().unwrap();

        if let Some(key) = maybe_key {
            match find_conflict(hotkeys, &action, key) {
                Some(conflicting) => {
                    self.conflict = Some(ConflictState {
                        action,
                        key,
                        conflicting,
                    });
                }
                None => {
                    set_key(hotkeys, &action, key);
                }
            }
        }
    }

    fn show_conflict(&mut self, ui: &mut egui::Ui, hotkeys: &mut HotkeyConfig) {
        let Some(conflict) = &self.conflict else {
            return;
        };
        let other = ACTIONS
            .iter()
            .find(|(id, _)| *id == conflict.conflicting)
            .map_or("", |(_, label)| label);
        ui.label(format!(
            "{}は「{other}」に割り当て済みです",
            key_label(conflict.key)
        ));
        let mut resolve = None;
        ui.horizontal(|ui| {
            if ui.button("割り当てを入れ替える").clicked() {
                resolve = Some(true);
            }
            if ui.button("変更しない").clicked() {
                resolve = Some(false);
            }
        });
        if let Some(swap) = resolve
            && let Some(conflict) = self.conflict.take()
            && swap
        {
            let old = get_key(hotkeys, &conflict.action);
            set_key(hotkeys, &conflict.conflicting, old);
            set_key(hotkeys, &conflict.action, conflict.key);
        }
    }

    fn show_settings_window(&mut self, ctx: &mut egui::Ui, hotkeys: &mut HotkeyConfig) {
        let mut open = self.open;
        egui::Window::new("設定")
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .vscroll(true)
            .show(ctx, |ui| {
                if self.capturing.is_some() {
                    ui.label("割り当てるキーを押してください（Escで中止）");
                } else if self.conflict.is_some() {
                    self.show_conflict(ui, hotkeys);
                } else {
                    ui.label("ショートカットキー");
                }
                ui.add_space(8.0);

                egui::Grid::new("hotkey_grid")
                    .num_columns(3)
                    .spacing([16.0, 8.0])
                    .show(ui, |ui| {
                        for (action, label) in ACTIONS {
                            let current = get_key(hotkeys, action);
                            Self::row(ui, &mut self.capturing, label, action, current);
                        }
                    });

                ui.add_space(8.0);
                if ui.button("初期設定に戻す").clicked() {
                    *hotkeys = HotkeyConfig::default();
                    self.capturing = None;
                    self.conflict = None;
                }
            });
        self.open = open;
    }

    fn row(
        ui: &mut egui::Ui,
        capturing: &mut Option<String>,
        label: &str,
        action: &str,
        current: egui::Key,
    ) {
        const KEY_COL_WIDTH: f32 = 150.0;

        ui.label(label);

        let height = ui.spacing().interact_size.y;
        if capturing.as_deref() == Some(action) {
            ui.add_sized([KEY_COL_WIDTH, height], egui::Label::new("キー入力待ち"));
            if ui.button("中止").clicked() {
                *capturing = None;
            }
        } else {
            ui.add_sized(
                [KEY_COL_WIDTH, height],
                egui::Label::new(key_label(current)),
            );
            if ui.button("変更").clicked() {
                *capturing = Some(action.to_string());
            }
        }

        ui.end_row();
    }
}
