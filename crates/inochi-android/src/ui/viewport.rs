use crate::state::{EditorMode, EditorState};

/// Draws subtle mode & hint badges over the central viewport.
pub fn draw_viewport_overlay(ctx: &egui::Context, state: &mut EditorState) {
    let hint = match state.mode {
        EditorMode::Rig => "Rig Mode: 1-finger drag moves node • 2-finger pinch/pan camera",
        EditorMode::Mesh => "Mesh Mode: Tap/drag vertex • Double-tap adds vertex • 2-finger pinch/pan",
        EditorMode::Test => "Test Mode: Live parameter & physics preview • 2-finger pinch/pan",
    };

    egui::Area::new(egui::Id::new("viewport_hint"))
        .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -8.0))
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style())
                .fill(egui::Color32::from_black_alpha(150))
                .show(ui, |ui| {
                    ui.label(egui::RichText::new(hint).small().color(egui::Color32::LIGHT_GRAY));
                });
        });
}
