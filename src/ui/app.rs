use crate::bookmarks::Bookmarks;
use crate::config::AppConfig;
use crate::ui::bookmark_panel::{Action, BookmarkPanel};
use crate::ui::config_window::{ConfigWindow, key_label};
use crate::ui::log_window::LogWindow;
use crate::ui::seekbar::SeekbarWidget;
use crate::ui::toast::*;
use crate::video::mpv_manager::MpvManager;
use crate::video::mpv_texture_renderer::MpvTextureRenderer;
use crate::video::thumbnail::ThumbnailManager;
use arboard::Clipboard;
use eframe::glow;
use eframe::{Frame, egui};
use egui::Ui;
use egui_glow::CallbackFn;
use egui_phosphor::regular;
use glow::Context;
use rfd::FileDialog;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// 読み込みが終わってから移動する位置
struct PendingSeek {
    time: f64,
    loads_before: u64,
}

pub struct App {
    bookmarks: Bookmarks,
    bookmark_panel: BookmarkPanel,
    current_path: Option<String>,
    /// ブックマークで別の録画へ移る前のファイルと位置
    return_to: Option<(String, f64)>,
    pending_seek: Option<PendingSeek>,
    mpv: MpvManager,
    gl: Arc<Context>,
    gl_renderer: Arc<Mutex<MpvTextureRenderer>>,
    ipc_rx: std::sync::mpsc::Receiver<String>,
    config: AppConfig,
    log_window: LogWindow,
    config_window: ConfigWindow,
    thumbnail_manager: Option<ThumbnailManager>,
    clipboard: Option<Clipboard>,
    toast: Option<Toast>,
    drag_pos: Option<f64>,
    last_seek_time: f64,
    pre_maximize_rect: Option<egui::Rect>,
    cursors: BTreeMap<u32, egui::TextureHandle>,
    pre_maximize_inner_size: egui::Vec2,
    panel_h: f32,
    /// このフレームの描画前に、メニューが開いていたか
    popup_was_open: bool,
    title_bar_refreshed: bool,
}

impl App {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        config: AppConfig,
        initial_file: Option<String>,
        ipc_rx: std::sync::mpsc::Receiver<String>,
    ) -> Self {
        let get_proc = cc
            .get_proc_address
            .as_ref()
            .expect("eframe must be initialised with a GL context");

        Self::set_initial_visual(cc);

        let gl = cc.gl.as_ref().expect("eframe GL context unavailable");
        let gl_renderer = Arc::new(Mutex::new(MpvTextureRenderer::new(gl)));

        let mut cursors = BTreeMap::new();
        cursors.insert(
            32,
            Self::load_image(
                &cc.egui_ctx,
                "cursor_32",
                include_bytes!("../../lib/cursor/cursor32.png"),
            ),
        );
        cursors.insert(
            48,
            Self::load_image(
                &cc.egui_ctx,
                "cursor_48",
                include_bytes!("../../lib/cursor/cursor48.png"),
            ),
        );
        cursors.insert(
            64,
            Self::load_image(
                &cc.egui_ctx,
                "cursor_64",
                include_bytes!("../../lib/cursor/cursor64.png"),
            ),
        );
        cursors.insert(
            128,
            Self::load_image(
                &cc.egui_ctx,
                "cursor_128",
                include_bytes!("../../lib/cursor/cursor128.png"),
            ),
        );

        let mut app = Self {
            bookmarks: Bookmarks::load(),
            bookmark_panel: BookmarkPanel::new(config.sidebar_width, config.bookmarks_show_all),
            current_path: None,
            return_to: None,
            pending_seek: None,
            mpv: MpvManager::new(&**get_proc, &config).expect(""),
            gl: Arc::clone(gl),
            gl_renderer,
            ipc_rx,
            pre_maximize_inner_size: egui::Vec2::new(
                config.window_width as f32,
                config.window_height as f32,
            ),
            config,
            log_window: LogWindow::new(),
            config_window: ConfigWindow::default(),
            thumbnail_manager: None,
            clipboard: Clipboard::new().ok(),
            toast: None,
            drag_pos: None,
            last_seek_time: 0.0,
            pre_maximize_rect: None,
            cursors,
            panel_h: 0.0,
            popup_was_open: false,
            title_bar_refreshed: false,
        };

        if let Some(initial_file) = initial_file {
            app.open(initial_file);
        }

        app
    }

    // ── Private ──────────────────────────────────────────────────────────

    fn set_initial_visual(cc: &eframe::CreationContext<'_>) {
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        let mut visuals = egui::Visuals::dark();
        visuals.override_text_color = Some(egui::Color32::from_gray(230));
        visuals.panel_fill = PANEL_FILL;
        // ボタンは枠も地色も持たせず、操作中だけ背景を出す
        visuals.widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
        visuals.widgets.inactive.bg_stroke = egui::Stroke::NONE;
        visuals.widgets.hovered.bg_stroke = egui::Stroke::NONE;
        visuals.widgets.active.bg_stroke = egui::Stroke::NONE;
        cc.egui_ctx.set_visuals(visuals);
    }

    fn load_image(ctx: &egui::Context, name: &str, image_data: &[u8]) -> egui::TextureHandle {
        let image = image::load_from_memory(image_data).unwrap().into_rgba8();
        let size = [image.width() as usize, image.height() as usize];
        let color_image =
            egui::ColorImage::from_rgba_unmultiplied(size, image.as_flat_samples().as_slice());

        ctx.load_texture(name, color_image, egui::TextureOptions::LINEAR)
    }

    fn show_toast(&mut self, text: impl Into<String>, kind: ToastKind) {
        self.toast = Some(Toast::new(text, kind));
    }

    fn open_file(&mut self) {
        if let Some(path) = FileDialog::new()
            .add_filter(
                "Video Files",
                &[
                    "mp4", "mkv", "ts", "avi", "mov", "wmv", "flv", "webm", "m4v", "mpeg", "mpg",
                    "m2ts", "mxf",
                ],
            )
            .pick_file()
        {
            let path_str = path.display().to_string();
            log::info!("Opening file: {}", path_str);

            self.open(path_str);
        }
    }

    fn open(&mut self, path: String) {
        // 相対パスで開いても、ブックマークは同じファイルとして扱う
        let path = std::path::absolute(&path).map_or(path, |p| p.display().to_string());
        self.current_path = Some(path.clone());
        self.return_to = None;
        self.pending_seek = None;

        self.thumbnail_manager = Some(ThumbnailManager::new(path.clone()));

        self.drag_pos = None;
        self.last_seek_time = 0.0;

        self.mpv.load_file(&path);
    }

    fn close_video(&mut self) {
        self.mpv.close_file();
        self.current_path = None;
        self.return_to = None;
        self.pending_seek = None;
    }

    fn current_file(&self) -> Option<&str> {
        self.current_path.as_deref().filter(|_| self.mpv.is_loaded)
    }

    fn add_bookmark(&mut self) {
        let Some(path) = self.current_file().map(str::to_owned) else {
            return;
        };
        match self.bookmarks.add(&path, self.mpv.current_time) {
            Ok(name) => self.show_toast(format!("「{name}」を追加しました"), ToastKind::Success),
            Err(e) => self.bookmark_error(e),
        }
    }

    fn bookmark_error(&mut self, error: anyhow::Error) {
        log::error!("bookmarks: {error:#}");
        self.show_toast("ブックマークを保存できませんでした", ToastKind::Error);
    }

    /// 別のファイルなら開き直し、読み込み完了後に移動する
    fn go_to(&mut self, path: String, time: f64) {
        if self.current_file() == Some(path.as_str()) {
            self.mpv.seek_absolute(time);
            return;
        }
        let loads_before = self.mpv.load_count();
        self.open(path);
        self.pending_seek = Some(PendingSeek { time, loads_before });
    }

    fn apply_pending_seek(&mut self) {
        if let Some(pending) = &self.pending_seek
            && self.mpv.load_count() > pending.loads_before
            && self.mpv.duration > 0.0
        {
            self.mpv.seek_absolute(pending.time);
            self.pending_seek = None;
        }
    }

    fn ui_bookmark_panel(&mut self, ui: &mut Ui) {
        let current = self.current_file().map(str::to_owned);
        let (action, result) = self.bookmark_panel.show(
            ui,
            &mut self.bookmarks,
            current.as_deref(),
            self.return_to.is_some(),
        );
        if let Err(e) = result {
            self.bookmark_error(e);
        }
        match action {
            Some(Action::Add) => self.add_bookmark(),
            Some(Action::Jump { path, time }) => {
                // 何度移っても、最初に見ていた録画へ戻れるようにする
                let origin = self.return_to.take().or_else(|| {
                    current
                        .filter(|c| *c != path)
                        .map(|c| (c, self.mpv.current_time))
                });
                self.go_to(path, time);
                self.return_to = origin;
            }
            Some(Action::Back) => {
                if let Some((path, time)) = self.return_to.take() {
                    if std::path::Path::new(&path).is_file() {
                        self.go_to(path, time);
                    } else {
                        self.show_toast("ファイルが見つかりません", ToastKind::Error);
                    }
                }
            }
            None => (),
        }
    }

    fn capture_frame(&self) -> Option<(Vec<u8>, u32, u32)> {
        let tex_id = self.mpv.video_texture_id();

        if tex_id == 0 {
            return None;
        }

        let tex_size = self.mpv.video_size();

        self.gl_renderer
            .lock()
            .ok()
            .and_then(|r| r.capture_texture(&self.gl, tex_id, tex_size.x as u32, tex_size.y as u32))
    }

    fn save_frame_as_image(&mut self) {
        let Some((rgb_data, width, height)) = self.capture_frame() else {
            self.show_toast("フレームを取得できませんでした", ToastKind::Error);
            return;
        };

        let was_playing = self.mpv.is_playing;

        if was_playing {
            self.mpv.toggle_pause();
        }

        let Some(path) = FileDialog::new()
            .add_filter("PNG", &["png"])
            .set_file_name("capture.png")
            .save_file()
        else {
            return;
        };

        let img =
            image::RgbImage::from_raw(width, height, rgb_data).expect("Failed to create image");

        if let Err(e) = img.save(&path) {
            let msg = "画像を保存できませんでした";
            log::error!("{}: {}", msg, e);
            self.show_toast(msg, ToastKind::Error);
        } else {
            let msg = "画像を保存しました";
            log::info!("{}: {:?}", msg, path);
            self.show_toast(msg, ToastKind::Success);
        }

        if was_playing {
            self.mpv.toggle_pause();
        }
    }

    fn copy_frame_to_clipboard(&mut self) {
        let Some((rgb_data, width, height)) = self.capture_frame() else {
            self.show_toast("フレームを取得できませんでした", ToastKind::Error);
            return;
        };

        let Some(cb) = &mut self.clipboard else {
            self.show_toast("クリップボードを使用できません", ToastKind::Error);
            return;
        };

        let rgba: Vec<u8> = rgb_data
            .chunks_exact(3)
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect();

        let img = arboard::ImageData {
            width: width as usize,
            height: height as usize,
            bytes: std::borrow::Cow::Owned(rgba),
        };

        if let Err(e) = cb.set_image(img) {
            let msg = "クリップボードにコピーできませんでした";
            log::error!("{}: {}", msg, e);
            self.show_toast(msg, ToastKind::Error);
        } else {
            let msg = "クリップボードにコピーしました";
            log::info!("{}", msg);
            self.show_toast(msg, ToastKind::Success);
        }
    }

    fn handle_ipc(&mut self, ui: &Ui) {
        if let Ok(path) = self.ipc_rx.try_recv() {
            self.open(path);
            ui.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
    }
}

const BTN_SIZE: f32 = 16.0;
const ICON_BTN: egui::Vec2 = egui::vec2(30.0, 28.0);
const PANEL_FILL: egui::Color32 = egui::Color32::from_rgb(28, 28, 30);

fn icon_button(ui: &mut Ui, icon: &str, tooltip: impl Into<egui::WidgetText>) -> egui::Response {
    ui.add(egui::Button::new(egui::RichText::new(icon).size(BTN_SIZE)).min_size(ICON_BTN))
        .on_hover_text(tooltip)
}

fn format_time(t: f64) -> String {
    let h = (t / 3600.0).floor() as u32;
    let m = ((t % 3600.0) / 60.0).floor() as u32;
    let sec = t % 60.0;
    if h > 0 {
        format!("{:02}:{:02}:{:05.2}", h, m, sec)
    } else {
        format!("{:02}:{:05.2}", m, sec)
    }
}

impl App {
    fn handle_volume_scroll(&mut self, ui: &mut Ui, response: &egui::Response) {
        if response.hovered() {
            let scroll_y = ui.input_mut(|i| {
                let mut delta = 0.0;
                i.events.retain(|e| {
                    if let egui::Event::MouseWheel { delta: d, .. } = e {
                        delta = d.y;
                        false
                    } else {
                        true
                    }
                });
                delta
            });

            if scroll_y != 0.0 {
                let step = 5;
                let delta = if scroll_y > 0.0 { step } else { -step };
                let new_vol = (self.mpv.volume as i32 + delta).clamp(0, 120);
                self.mpv.set_volume(new_vol as u32);

                if new_vol == 0 {
                    self.mpv.is_muted = true;
                } else if scroll_y > 0.0 {
                    self.mpv.is_muted = false;
                }
            }
        }
    }

    fn update(&mut self, _ui: &Ui) {
        self.mpv.update_frame();
    }

    fn update_config(&mut self, ui: &Ui) {
        let is_maximized = ui.input(|i| i.viewport().maximized.unwrap_or(false));
        let outer_rect = ui.input(|i| i.viewport().outer_rect);
        let inner_rect = ui.input(|i| i.viewport().inner_rect);

        if !is_maximized {
            if let (Some(outer), Some(inner)) = (outer_rect, inner_rect) {
                self.pre_maximize_rect = Some(outer);
                self.pre_maximize_inner_size = inner.size();
                self.config.window_x = outer.min.x as i32;
                self.config.window_y = outer.min.y as i32;
                self.config.window_width = inner.width() as i32;
                self.config.window_height = inner.height() as i32;
            }
        }

        if !is_maximized && self.config.is_maximized {
            if let Some(rect) = self.pre_maximize_rect {
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::OuterPosition(rect.min));
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::InnerSize(
                    self.pre_maximize_inner_size,
                ));
            }
        }

        self.config.is_maximized = is_maximized;
    }

    fn handle_shortcuts(&mut self, ui: &Ui) {
        if ui.egui_wants_keyboard_input() {
            return;
        }

        if self.config_window.capturing.is_some() {
            return;
        }

        let hk = self.config.hotkeys.clone();
        let mut zoom_req: Option<f32> = None;
        let mut add_bookmark = false;
        ui.input(|i| {
            add_bookmark = i.key_pressed(hk.bookmark) && !i.modifiers.any();
            if i.key_pressed(hk.play_pause) {
                self.mpv.toggle_pause();
            }
            if i.key_pressed(hk.seek_backward) {
                self.mpv.seek(-5.0);
            }
            if i.key_pressed(hk.seek_forward) {
                self.mpv.seek(5.0);
            }
            if i.key_pressed(hk.seek_start) {
                self.mpv.seek_start();
            }
            if i.key_pressed(hk.seek_end) {
                self.mpv.seek_end();
            }
            if i.key_pressed(hk.frame_step) {
                self.mpv.frame_step();
            }
            if i.key_pressed(hk.frame_back_step) {
                self.mpv.frame_back_step();
            }
            if i.key_pressed(hk.seek_marker) {
                self.mpv.seek_absolute(self.mpv.marker_time);
            }
            if i.key_pressed(hk.mute) {
                self.mpv.toggle_mute();
            }

            if i.modifiers.alt && !i.modifiers.ctrl && !i.modifiers.shift {
                if i.key_pressed(hk.zoom_quarter) {
                    zoom_req = Some(0.25);
                }
                if i.key_pressed(hk.zoom_half) {
                    zoom_req = Some(0.5);
                }
                if i.key_pressed(hk.zoom_original) {
                    zoom_req = Some(1.0);
                }
                if i.key_pressed(hk.zoom_double) {
                    zoom_req = Some(2.0);
                }
            }
        });

        if add_bookmark {
            self.add_bookmark();
        }

        if let Some(s) = zoom_req {
            self.apply_zoom_key(ui.ctx(), s);
        }
    }

    fn apply_zoom_key(&mut self, ctx: &egui::Context, scale: f32) {
        if !self.mpv.is_loaded {
            return;
        }
        let v = self.mpv.video_size();
        if v.x <= 0.0 || v.y <= 0.0 {
            return;
        }

        let (inner, outer, monitor, maximized) = ctx.input(|i| {
            let vp = i.viewport();
            (
                vp.inner_rect,
                vp.outer_rect,
                vp.monitor_size,
                vp.maximized.unwrap_or(false),
            )
        });

        let ppp = ctx.pixels_per_point();
        let ui_h = self.panel_h;

        let frame = match (inner, outer) {
            (Some(i), Some(o)) => o.size() - i.size(),
            _ => egui::Vec2::ZERO,
        };

        let sidebar = if self.bookmark_panel.open {
            self.bookmark_panel.width
        } else {
            0.0
        };
        let mut w = (v.x * scale / ppp + sidebar).max(crate::window::MIN_W);
        let mut h = (v.y * scale / ppp + ui_h).max(crate::window::MIN_H);
        if let Some(m) = monitor {
            w = w.min(m.x - frame.x);
            h = h.min(m.y - frame.y);
        }
        let size = egui::vec2(w, h);

        if maximized {
            self.pre_maximize_inner_size = size;
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
    }

    fn handle_drag_and_drop(&mut self, ui: &Ui) {
        let dropped = ui.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()));

        let Some(path) = dropped else {
            return;
        };

        let path_str = path.display().to_string();
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase();

        match ext.as_str() {
            "mp4" | "mkv" | "ts" | "avi" | "mov" | "wmv" | "flv" | "webm" | "m4v" | "mpeg"
            | "mpg" | "m2ts" | "mxf" => {
                log::info!("ファイルをドロップしました: {}", path_str);
                self.open(path_str);
            }
            _ => {
                let msg = format!("対応していない形式です: {}", ext);
                log::warn!("{}", msg);
                self.show_toast(msg, ToastKind::Error);
            }
        }
    }

    fn ui_app_menu(&mut self, ui: &mut Ui) {
        let button = egui::Button::new(egui::RichText::new(regular::DOTS_THREE).size(BTN_SIZE))
            .min_size(ICON_BTN);
        let (response, _) = egui::containers::menu::MenuButton::from_button(button).ui(ui, |ui| {
            if ui.button("動画を閉じる").clicked() {
                self.close_video();
                ui.close();
            }
            if ui.button("設定").clicked() {
                self.config_window.open = true;
                ui.close();
            }
            if ui.button("ログ").clicked() {
                self.log_window.toggle();
                ui.close();
            }
            ui.separator();
            if ui.button("終了").clicked() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
        response.on_hover_text("メニュー");
    }

    fn ui_empty_state(&mut self, ui: &mut Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() / 2.0 - 56.0).max(0.0));
            ui.label("動画ファイルをここにドロップしても開けます");
            ui.add_space(12.0);
            let clicked = ui
                .scope(|ui| {
                    let widgets = &mut ui.visuals_mut().widgets;
                    widgets.inactive.weak_bg_fill = egui::Color32::from_rgb(40, 100, 200);
                    widgets.hovered.weak_bg_fill = egui::Color32::from_rgb(60, 125, 230);
                    widgets.active.weak_bg_fill = egui::Color32::from_rgb(30, 80, 165);

                    let primary = egui::Button::new(
                        egui::RichText::new("動画を開く")
                            .size(BTN_SIZE)
                            .color(egui::Color32::WHITE),
                    )
                    .min_size(egui::vec2(160.0, 36.0));
                    ui.add(primary).clicked()
                })
                .inner;
            if clicked {
                self.open_file();
            }
            ui.add_space(12.0);
            // 中央寄せのため、2つのボタンの幅ぶんを確保する
            ui.allocate_ui_with_layout(
                egui::vec2(260.0, ICON_BTN.y),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    if ui
                        .add(egui::Button::new("設定").min_size(egui::vec2(60.0, 28.0)))
                        .clicked()
                    {
                        self.config_window.open = true;
                    }
                    if ui
                        .add(egui::Button::new("ログ").min_size(egui::vec2(60.0, 28.0)))
                        .clicked()
                    {
                        self.log_window.toggle();
                    }
                    if ui
                        .add(egui::Button::new("ブックマーク").min_size(egui::vec2(120.0, 28.0)))
                        .clicked()
                    {
                        self.bookmark_panel.open = !self.bookmark_panel.open;
                    }
                },
            );
        });
    }

    fn ui_video_area(&mut self, ui: &mut Ui) {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(egui::Color32::BLACK))
            .show(ui, |ui| {
                if !self.mpv.is_loaded {
                    self.ui_empty_state(ui);
                    return;
                }

                let tex_id = self.mpv.video_texture_id();

                let available_rect = ui.available_rect_before_wrap();

                let tex_size = self.mpv.video_size();
                let scale =
                    (available_rect.width() / tex_size.x).min(available_rect.height() / tex_size.y);
                let display_size = tex_size * scale;

                let rect = egui::Rect::from_center_size(available_rect.center(), display_size);

                // 映像の縦横比にかかわらず、黒帯を含む領域全体で操作を受ける
                let response = ui.interact(available_rect, ui.scope_id(), egui::Sense::click());
                // メニューを閉じるためのクリックでは、再生状態を変えない
                if response.clicked() && !self.popup_was_open {
                    self.mpv.toggle_pause();
                }

                self.handle_volume_scroll(ui, &response);
                response.context_menu(|ui| self.ui_video_context_menu(ui));

                if tex_id != 0 {
                    let renderer = Arc::clone(&self.gl_renderer);
                    ui.painter().add(egui::PaintCallback {
                        rect,
                        callback: Arc::new(CallbackFn::new(move |info, painter| {
                            if let Ok(r) = renderer.lock() {
                                r.paint(painter.gl(), &info, rect, tex_id);
                            }
                        })),
                    });
                }
            });
    }

    fn ui_video_context_menu(&mut self, ui: &mut Ui) {
        ui.menu_button("ブックマーク", |ui| {
            ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| {
                if ui.button("現在の位置を追加").clicked() {
                    self.add_bookmark();
                    ui.close();
                }
                if ui.button("一覧を開く").clicked() {
                    self.bookmark_panel.open = true;
                    ui.close();
                }
            });
        });
        self.ui_audio_track_menu(ui);
        ui.separator();
        if ui.button("動画を閉じる").clicked() {
            self.close_video();
            ui.close();
        }
    }

    fn ui_audio_track_menu(&mut self, ui: &mut Ui) {
        let tracks = self.mpv.audio_tracks();
        if tracks.is_empty() {
            ui.add_enabled(false, egui::Button::new("音声トラック"));
            return;
        }

        ui.menu_button("音声トラック", |ui| {
            // 行のどこを押しても選べるように、項目を横幅いっぱいにする
            ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| {
                for track in tracks {
                    let name = track
                        .title
                        .as_deref()
                        .or(track.lang.as_deref())
                        .unwrap_or("名称なし");
                    let label = format!("{}: {name}", track.id);
                    if ui.selectable_label(track.selected, label).clicked() {
                        self.mpv.select_audio_track(track.id);
                        ui.close();
                    }
                }
            });
        });
    }

    fn ui_seekbar(&mut self, ui: &mut Ui) {
        let mut seek_request = None;
        let mut marker_request = None;
        let current = self.current_file().map(str::to_owned);
        let marks: Vec<f64> = self
            .bookmarks
            .all()
            .iter()
            .filter(|b| Some(b.path.as_str()) == current.as_deref())
            .map(|b| b.time)
            .collect();
        ui.add(SeekbarWidget::new(
            &self.mpv,
            &mut seek_request,
            &mut marker_request,
            &mut self.thumbnail_manager,
            &mut self.drag_pos,
            &mut self.last_seek_time,
            &marks,
        ));

        if let Some(time) = seek_request {
            self.mpv.seek_absolute(time);
        }

        if let Some(time) = marker_request {
            self.mpv.marker_time = time;
        }
    }

    fn ui_transport(&mut self, ui: &mut Ui) {
        let hk = self.config.hotkeys.clone();
        let tip = |text: &str, key| format!("{text} [{}]", key_label(key));

        if icon_button(ui, regular::SKIP_BACK, tip("先頭に戻る", hk.seek_start)).clicked() {
            self.mpv.seek_start();
        }
        if icon_button(ui, regular::REWIND, tip("5秒戻る", hk.seek_backward)).clicked() {
            self.mpv.seek(-5.0);
        }
        let play = if self.mpv.is_playing {
            regular::PAUSE
        } else {
            regular::PLAY
        };
        if icon_button(ui, play, tip("再生/一時停止", hk.play_pause)).clicked() {
            self.mpv.toggle_pause();
        }
        if icon_button(ui, regular::FAST_FORWARD, tip("5秒進む", hk.seek_forward)).clicked() {
            self.mpv.seek(5.0);
        }
        if icon_button(ui, regular::SKIP_FORWARD, tip("末尾に移動", hk.seek_end)).clicked() {
            self.mpv.seek_end();
        }
    }

    /// 右寄せで並べるので、画面上では下の記述順と逆になる
    fn ui_tools(&mut self, ui: &mut Ui) {
        self.ui_app_menu(ui);
        if icon_button(ui, regular::FOLDER_OPEN, "動画を開く").clicked() {
            self.open_file();
        }
        if icon_button(ui, regular::CLIPBOARD, "現在のフレームをコピー").clicked() {
            self.copy_frame_to_clipboard();
        }
        if icon_button(ui, regular::CAMERA, "現在のフレームを保存").clicked() {
            self.save_frame_as_image();
        }
        ui.add_space(12.0);

        // 狭い幅では時刻表示と重なるため、スライダーを畳む（ホイール操作は残る）
        if ui.ctx().content_rect().width() >= 760.0 {
            let mut volume = if self.mpv.is_muted {
                0
            } else {
                self.mpv.volume
            };
            let slider = ui
                .add(egui::Slider::new(&mut volume, 0..=100).show_value(false))
                .on_hover_text(format!("音量 {volume}%"));
            if slider.changed() {
                self.mpv.set_mute(false);
                self.mpv.is_muted = false;
                self.mpv.set_volume(volume);
            }
            self.handle_volume_scroll(ui, &slider);
        }

        let speaker = if self.mpv.is_muted || self.mpv.volume == 0 {
            regular::SPEAKER_SIMPLE_SLASH
        } else {
            regular::SPEAKER_HIGH
        };
        let tip = format!("ミュート [{}]", key_label(self.config.hotkeys.mute));
        let button = icon_button(ui, speaker, tip);
        if button.clicked() {
            self.mpv.toggle_mute();
        }
        self.handle_volume_scroll(ui, &button);
    }

    fn ui_diff_control(&mut self, ui: &mut Ui) {
        let pin = icon_button(
            ui,
            regular::MAP_PIN_SIMPLE,
            "左クリックで現在位置を始点に設定、右クリックで始点を0秒に戻す",
        );
        if pin.clicked() {
            self.mpv.marker_time = self.mpv.current_time;
        }
        if pin.secondary_clicked() {
            self.mpv.marker_time = 0.0;
        }

        let diff = (self.mpv.current_time - self.mpv.marker_time).abs();
        let text = if diff < 60.0 {
            format!("差分 {diff:.1}秒")
        } else {
            format!("差分 {}分{:04.1}秒", (diff / 60.0).floor(), diff % 60.0)
        };
        ui.label(egui::RichText::new(text).size(BTN_SIZE))
            .on_hover_text(format!("{diff:.1}秒"));

        // 上の段は狭い幅で余白がないため、この段に置く
        ui.add_space(8.0);
        let tip = format!(
            "ブックマーク一覧（追加は{}キー）",
            key_label(self.config.hotkeys.bookmark)
        );
        if icon_button(ui, regular::BOOKMARKS_SIMPLE, tip).clicked() {
            self.bookmark_panel.open = !self.bookmark_panel.open;
        }
    }

    /// 右寄せで並べるので、大きい秒数から追加する
    fn ui_skip_buttons(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.x = 2.0;
        let size = egui::vec2(32.0, ICON_BTN.y);

        for step in [270, 180, 120, 90, 60, 30, 15, 10] {
            let response = ui
                .add(egui::Button::new(step.to_string()).min_size(size))
                .on_hover_text(format!(
                    "左クリックで{step}秒戻る、右クリックで{step}秒進む"
                ));
            if response.clicked() {
                self.mpv.seek(-f64::from(step));
            }
            if response.secondary_clicked() {
                self.mpv.seek(f64::from(step));
            }
        }

        let frame = ui
            .add(egui::Button::new("1f").min_size(size))
            .on_hover_text("左クリックで1フレーム戻る、右クリックで1フレーム進む");
        if frame.clicked() {
            self.mpv.frame_back_step();
        }
        if frame.secondary_clicked() {
            self.mpv.frame_step();
        }
        ui.add_space(8.0);
        ui.label("秒移動");
    }

    fn ui_control_panel(&mut self, ui: &mut Ui) {
        if !self.mpv.is_loaded {
            self.panel_h = 0.0;
            return;
        }
        let r = egui::Panel::bottom("control_panel")
            .show_separator_line(false)
            .frame(
                egui::Frame::NONE
                    .fill(PANEL_FILL)
                    .inner_margin(egui::Margin::symmetric(12, 8)),
            )
            .show(ui, |ui| {
                self.ui_seekbar(ui);
                let row = egui::vec2(ui.available_width(), ICON_BTN.y);
                let left = egui::Layout::left_to_right(egui::Align::Center);
                let right = egui::Layout::right_to_left(egui::Align::Center);

                ui.allocate_ui_with_layout(row, left, |ui| {
                    self.ui_transport(ui);
                    ui.add_space(12.0);
                    let time = format!(
                        "{} / {}",
                        format_time(self.mpv.current_time),
                        format_time(self.mpv.duration)
                    );
                    ui.label(egui::RichText::new(time).size(BTN_SIZE * 1.25));
                    ui.with_layout(right, |ui| self.ui_tools(ui));
                });
                ui.add_space(4.0);
                ui.allocate_ui_with_layout(row, left, |ui| {
                    self.ui_diff_control(ui);
                    ui.with_layout(right, |ui| self.ui_skip_buttons(ui));
                });
            });
        self.panel_h = r.response.rect.height();
    }

    fn ui_open_log_window(&mut self, ui: &mut Ui) {
        if self.log_window.open {
            ui.show_viewport_immediate(
                egui::ViewportId::from_hash_of("log_window"),
                egui::ViewportBuilder::default()
                    .with_title("Chronos - Log")
                    .with_min_inner_size([700.0, 400.0]),
                |ctx, class| {
                    assert!(class == egui::ViewportClass::Immediate);

                    egui::CentralPanel::default().show(ctx, |ui| {
                        self.log_window.ui_content(ui);
                    });

                    if ctx.input(|i| i.viewport().close_requested()) {
                        self.log_window.open = false;
                    }
                },
            );
        }
    }

    fn ui_open_settings_window(&mut self, ui: &mut Ui) {
        self.config_window.show(ui, &mut self.config.hotkeys);
    }

    fn ui_show_toast(&mut self, ui: &mut Ui) {
        if let Some(toast) = &self.toast {
            if toast.start_time.elapsed().as_secs_f32() > 3.0 {
                self.toast = None;
            } else {
                toast.show(ui);
            }
        }
    }

    fn draw_software_cursor(&mut self, ui: &Ui) {
        if let Some(mouse_pos) = ui.pointer_latest_pos() {
            ui.set_cursor_icon(egui::CursorIcon::None);

            let base_size = 32.0;

            let scale_factor = ui.pixels_per_point();
            let target_pixels = (base_size * scale_factor).round() as u32;

            let selected_size = match target_pixels {
                0..=39 => 32,
                40..=55 => 48,
                56..=79 => 64,
                80..111 => 96,
                _ => 128,
            };

            if let Some(texture) = self.cursors.get(&selected_size) {
                let painter = ui.layer_painter(egui::LayerId::new(
                    egui::Order::Tooltip,
                    egui::Id::unique("software_cursor_layer"),
                ));

                let logical_rect =
                    egui::Rect::from_min_size(mouse_pos, egui::vec2(base_size, base_size));

                painter.image(
                    texture.id(),
                    logical_rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            }
        }
    }
}

// ── eframe::App ───────────────────────────────────────────────────────────────

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut Frame) {
        if !self.title_bar_refreshed
            && ui.ctx().cumulative_frame_nr() > 1
            && ui.input(|i| i.viewport().focused == Some(true))
        {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::SetTheme(egui::SystemTheme::Dark));
            self.title_bar_refreshed = true;
        }

        self.update_config(ui);

        self.handle_ipc(ui);

        self.handle_shortcuts(ui);

        self.handle_drag_and_drop(ui);

        self.update(ui);

        // 各パネルがメニューを閉じる前に調べる
        self.popup_was_open =
            egui::Popup::is_any_open(ui.ctx()) || self.bookmark_panel.is_editing();
        self.apply_pending_seek();
        self.ui_control_panel(ui);

        // 操作パネルの後に置き、映像の領域だけを狭める
        self.ui_bookmark_panel(ui);

        self.ui_video_area(ui);

        self.ui_show_toast(ui);

        self.ui_open_log_window(ui);

        self.ui_open_settings_window(ui);

        self.draw_software_cursor(ui);

        ui.request_repaint();
    }

    fn on_exit(&mut self, gl: Option<&Context>) {
        if let Some(gl) = gl {
            if let Ok(mut r) = self.gl_renderer.lock() {
                r.destroy(gl);
            }
        }

        self.config.volume = self.mpv.get_volume();
        self.config.sidebar_width = self.bookmark_panel.width;
        self.config.bookmarks_show_all = self.bookmark_panel.show_all;
        if let Err(e) = self.config.save() {
            log::error!("Couldn't save config file: {:?}", e);
        }
    }
}
