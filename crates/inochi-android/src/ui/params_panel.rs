use inochi_core::Parameter;

use crate::state::EditorState;

pub fn draw_params_panel(ctx: &egui::Context, state: &mut EditorState) {
    egui::TopBottomPanel::bottom("params_panel")
        .resizable(true)
        .default_height(190.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Parameters");
                if ui.button("+ 1D Param").clicked() {
                    let id = state.puppet.next_param_id();
                    state
                        .puppet
                        .param
                        .push(Parameter::new_1d(id, format!("Param {id}"), -1.0, 1.0, 0.0));
                }
                if ui.button("Reset All").clicked() {
                    for p in &mut state.puppet.param {
                        p.value = p.defaults;
                    }
                }
                ui.checkbox(&mut state.physics_enabled, "Physics");
            });
            ui.separator();

            egui::ScrollArea::vertical().show(ui, |ui| {
                for p in &mut state.puppet.param {
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(&p.name).strong());
                            if ui.small_button("Reset").clicked() {
                                p.value = p.defaults;
                            }
                        });
                        if p.is_vec2 {
                            ui.add(
                                egui::Slider::new(&mut p.value.x, p.min.x..=p.max.x).text("X"),
                            );
                            ui.add(
                                egui::Slider::new(&mut p.value.y, p.min.y..=p.max.y).text("Y"),
                            );
                        } else {
                            ui.add(
                                egui::Slider::new(&mut p.value.x, p.min.x..=p.max.x).text("Val"),
                            );
                        }
                    });
                }
            });
        });
}
