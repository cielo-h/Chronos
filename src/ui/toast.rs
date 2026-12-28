use ::eframe::egui;
use std::time::Instant;

pub enum ToastKind {
    Success,
    Error,
}

pub struct Toast {
    pub text: String,
    pub kind: ToastKind,
    pub start_time: Instant,
}

impl Toast {
    pub fn new(text: impl Into<String>, kind: ToastKind) -> Self {
        Self {
            text: text.into(),
            kind,
            start_time: Instant::now(),
        }
    }

    pub fn show(&self, ctx: &egui::Context) {
        let fill = match self.kind {
            ToastKind::Success => egui::Color32::from_gray(50),
            ToastKind::Error => egui::Color32::from_rgb(180, 40, 40),
        };

        egui::Area::new(egui::Id::unique("toast_area"))
            .anchor(egui::Align2::CENTER_TOP, [0.0, 16.0])
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(fill)
                    .corner_radius(4.0)
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| ui.label(&self.text));
            });
    }
}
