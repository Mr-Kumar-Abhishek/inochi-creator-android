pub mod inspector_panel;
pub mod nodes_panel;
pub mod params_panel;
pub mod toolbar;
pub mod viewport;

use crate::state::EditorState;

/// Draws all touch-friendly `egui` panels and returns the remaining central viewport rect in logical points.
pub fn draw_editor_ui(ctx: &egui::Context, state: &mut EditorState) {
    // Increase touch targets slightly for mobile screens.
    ctx.style_mut(|s| {
        s.spacing.button_padding = egui::vec2(10.0, 6.0);
        s.spacing.interact_size.y = 28.0;
    });

    toolbar::draw_toolbar(ctx, state);

    if state.show_nodes_panel {
        nodes_panel::draw_nodes_panel(ctx, state);
    }

    if state.show_inspector_panel {
        inspector_panel::draw_inspector_panel(ctx, state);
    }

    if state.show_params_panel {
        params_panel::draw_params_panel(ctx, state);
    }

    viewport::draw_viewport_overlay(ctx, state);
}
