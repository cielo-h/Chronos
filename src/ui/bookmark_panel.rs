//! 開閉できるブックマークのサイドバー。
use crate::bookmarks::{Bookmark, Bookmarks};
use eframe::egui::{self, Color32, RichText, Ui};
use egui_phosphor::regular;
use std::collections::HashSet;
use std::path::Path;
use std::time::{Duration, Instant};

const WIDTH_RANGE: std::ops::RangeInclusive<f32> = 200.0..=480.0;
/// 削除の通知（元に戻す）を出しておく時間
const UNDO_DURATION: Duration = Duration::from_secs(6);

/// パネル内の操作のうち、再生側で処理するもの
pub enum Action {
    Jump { path: String, time: f64 },
    Back,
    Add,
}

struct Editing {
    id: u64,
    text: String,
    started: bool,
}

#[derive(Default)]
pub struct BookmarkPanel {
    pub open: bool,
    /// ドラッグで変えられる、現在の横幅
    pub width: f32,
    /// 「すべて」のタブを選んでいるか
    pub show_all: bool,
    filter: String,
    editing: Option<Editing>,
    /// 開こうとして見つからなかったファイル（起動中だけ保持する）
    missing: HashSet<String>,
    deleted: Option<(Bookmark, Instant)>,
}

enum Edit {
    Rename(u64, String),
    Delete(u64),
}

fn time_label(t: f64) -> String {
    let total = t.max(0.0) as u64;
    let (h, m, s) = (total / 3600, total / 60 % 60, total % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

fn file_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map_or_else(|| path.to_owned(), |n| n.to_string_lossy().into_owned())
}

impl BookmarkPanel {
    pub fn new(width: f32, show_all: bool) -> Self {
        Self {
            width,
            show_all,
            ..Self::default()
        }
    }

    pub fn is_editing(&self) -> bool {
        self.editing.is_some()
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        bookmarks: &mut Bookmarks,
        current: Option<&str>,
        can_go_back: bool,
    ) -> (Option<Action>, anyhow::Result<()>) {
        let mut action = None;
        let mut edit = None;
        let mut result = Ok(());
        if !self.open {
            self.editing = None;
            self.deleted = None;
            return (action, result);
        }

        self.deleted
            .take_if(|(_, at)| at.elapsed() >= UNDO_DURATION);

        let panel = egui::Panel::right("bookmark_panel")
            .resizable(true)
            .default_size(self.width)
            .size_range(WIDTH_RANGE)
            .frame(
                egui::Frame::NONE
                    .fill(Color32::from_rgb(36, 36, 39))
                    .inner_margin(10),
            )
            .show(ui, |ui| {
                // 中身が少なくても、指定した幅を保つ
                ui.take_available_width();
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.show_all, false, "この動画");
                    ui.selectable_value(&mut self.show_all, true, "すべて");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(regular::X).on_hover_text("閉じる").clicked() {
                            self.open = false;
                        }
                        if ui
                            .add_enabled(current.is_some(), egui::Button::new(regular::PLUS))
                            .on_hover_text("現在の位置を追加")
                            .clicked()
                        {
                            action = Some(Action::Add);
                        }
                    });
                });
                ui.add(
                    egui::TextEdit::singleline(&mut self.filter)
                        .hint_text("名前で絞り込む")
                        .desired_width(f32::INFINITY),
                );
                if can_go_back
                    && ui
                        .button(format!("{} 戻る", regular::ARROW_U_UP_LEFT))
                        .clicked()
                {
                    action = Some(Action::Back);
                }
                if let Some((deleted, _)) = &self.deleted {
                    let label = format!("「{}」を削除しました", deleted.display_name());
                    ui.add(egui::Label::new(label).truncate());
                    if ui.button("元に戻す").clicked()
                        && let Some((deleted, _)) = self.deleted.take()
                    {
                        result = bookmarks.restore(deleted);
                    }
                }
                if !bookmarks.can_save() {
                    ui.colored_label(Color32::LIGHT_RED, "bookmarks.jsonを読み込めません");
                }
                ui.add_space(6.0);

                let filter = self.filter.to_lowercase();
                let mut shown: Vec<Bookmark> = bookmarks
                    .all()
                    .iter()
                    .filter(|b| self.show_all || Some(b.path.as_str()) == current)
                    .filter(|b| b.display_name().to_lowercase().contains(&filter))
                    .cloned()
                    .collect();
                if shown.is_empty() {
                    ui.label(if filter.is_empty() {
                        "Bキーで現在の位置を追加できます"
                    } else {
                        "一致するブックマークはありません"
                    });
                    return;
                }

                // 再生中のファイルを先頭に、ほかは追加が新しいファイルから並べる
                let mut paths: Vec<String> = Vec::new();
                for bookmark in shown.iter().rev() {
                    if !paths.contains(&bookmark.path) {
                        paths.push(bookmark.path.clone());
                    }
                }
                paths.sort_by_key(|p| Some(p.as_str()) != current);
                shown.sort_by(|a, b| a.time.total_cmp(&b.time));

                egui::ScrollArea::vertical()
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        for path in &paths {
                            let missing = self.missing.contains(path);
                            if self.show_all {
                                ui.add_space(6.0);
                                ui.add(
                                    egui::Label::new(RichText::new(file_name(path)).weak())
                                        .truncate(),
                                )
                                .on_hover_text(path);
                            }
                            for bookmark in shown.iter().filter(|b| &b.path == path) {
                                self.row(ui, bookmarks, bookmark, missing, &mut action, &mut edit);
                            }
                        }
                    });
            });
        self.width = panel.response.rect.width();

        match edit {
            Some(Edit::Rename(id, name)) => result = bookmarks.rename(id, &name),
            Some(Edit::Delete(id)) => match bookmarks.remove(id) {
                Ok(removed) => self.deleted = removed.map(|b| (b, Instant::now())),
                Err(e) => result = Err(e),
            },
            None => (),
        }

        // 見つからないファイルは、押されるたびに確かめ直す
        if let Some(Action::Jump { path, .. }) = &action {
            if Path::new(path).is_file() {
                self.missing.remove(path);
            } else {
                self.missing.insert(path.clone());
                action = None;
            }
        }
        (action, result)
    }

    fn row(
        &mut self,
        ui: &mut Ui,
        bookmarks: &Bookmarks,
        bookmark: &Bookmark,
        missing: bool,
        action: &mut Option<Action>,
        edit: &mut Option<Edit>,
    ) {
        if self.editing.as_ref().is_some_and(|e| e.id == bookmark.id) {
            self.editor(ui, bookmarks, edit);
            return;
        }

        let start_editing = |panel: &mut Self| {
            panel.editing = Some(Editing {
                id: bookmark.id,
                text: bookmark.name.clone().unwrap_or_default(),
                started: true,
            });
        };

        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .button(regular::PENCIL_SIMPLE)
                    .on_hover_text("名前を変更")
                    .clicked()
                {
                    start_editing(self);
                }
                let time = RichText::new(time_label(bookmark.time));
                ui.label(if missing { time.weak() } else { time });

                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    let mut name = RichText::new(bookmark.display_name());
                    if missing {
                        name = name.color(Color32::from_gray(110));
                    }
                    let width = ui.available_width();
                    let response = ui.add(
                        egui::Button::new(name)
                            .truncate()
                            .min_size(egui::vec2(width, 24.0))
                            .right_text(""),
                    );
                    if response.clicked() {
                        *action = Some(Action::Jump {
                            path: bookmark.path.clone(),
                            time: bookmark.time,
                        });
                    }
                    response.context_menu(|ui| {
                        if ui.button("名前を変更").clicked() {
                            start_editing(self);
                            ui.close();
                        }
                        if ui.button("削除").clicked() {
                            *edit = Some(Edit::Delete(bookmark.id));
                            ui.close();
                        }
                    });
                });
            });
        });
        if missing {
            ui.colored_label(Color32::from_rgb(240, 90, 90), "ファイルが見つかりません");
        }
    }

    fn editor(&mut self, ui: &mut Ui, bookmarks: &Bookmarks, edit: &mut Option<Edit>) {
        let Some(editing) = &mut self.editing else {
            return;
        };
        let id = editing.id;
        let mut commit = None;
        let mut cancel = false;

        let area = ui.vertical(|ui| {
            let input = ui.add(
                egui::TextEdit::singleline(&mut editing.text)
                    .hint_text(format!("名称未設定{id}"))
                    .desired_width(f32::INFINITY),
            );
            let (enter, escape) = ui.input(|i| {
                (
                    i.key_pressed(egui::Key::Enter),
                    i.key_pressed(egui::Key::Escape),
                )
            });
            if escape {
                cancel = true;
            } else if enter {
                commit = Some(editing.text.clone());
            } else {
                // 編集中はショートカットが動かないように、入力欄にフォーカスを保つ
                input.request_focus();
            }
            for name in bookmarks.past_names(&editing.text).into_iter().take(5) {
                if ui.button(&name).clicked() {
                    commit = Some(name);
                }
            }
        });

        // 編集欄の外を押したら確定する
        let clicked_outside = !editing.started
            && ui.input(|i| {
                i.pointer.any_pressed()
                    && i.pointer
                        .interact_pos()
                        .is_some_and(|p| !area.response.rect.contains(p))
            });
        editing.started = false;
        if clicked_outside && commit.is_none() && !cancel {
            commit = Some(editing.text.clone());
        }

        if let Some(name) = commit {
            *edit = Some(Edit::Rename(id, name));
            self.editing = None;
        } else if cancel {
            self.editing = None;
        }
    }
}
