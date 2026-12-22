use crate::jni_bridge::{request_open_file, request_save_file};
use crate::state::{EditorMode, EditorState, FileRequestKind};

pub fn draw_toolbar(ctx: &egui::Context, state: &mut EditorState) {
    egui::TopBottomPanel::top("top_toolbar").show(ctx, |ui| {
        egui::ScrollArea::horizontal().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("New Empty").clicked() {
                        state.load_new_empty();
                        ui.close_menu();
                    }
                    if ui.button("Load Demo").clicked() {
                        state.load_demo();
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Open (.inp / .inx)").clicked() {
                        request_open_file(FileRequestKind::OpenPuppet, "*/*");
                        ui.close_menu();
                    }
                    if ui.button("Import PSD").clicked() {
                        request_open_file(FileRequestKind::ImportPsd, "*/*");
                        ui.close_menu();
                    }
                    if ui.button("Import PNG").clicked() {
                        request_open_file(FileRequestKind::ImportPng, "image/png");
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Save .inx").clicked() {
                        match state.serialize_puppet_bytes() {
                            Ok(bytes) => request_save_file(
                                &format!("{}.inx", state.puppet.meta.name),
                                "application/octet-stream",
                                &bytes,
                            ),
                            Err(e) => state.status_message = Some(format!("Serialize error: {e}")),
                        }
                        ui.close_menu();
                    }
                    if ui.button("Export .inp").clicked() {
                        match state.serialize_puppet_bytes() {
                            Ok(bytes) => request_save_file(
                                &format!("{}.inp", state.puppet.meta.name),
                                "application/octet-stream",
                                &bytes,
                            ),
                            Err(e) => state.status_message = Some(format!("Serialize error: {e}")),
                        }
                        ui.close_menu();
                    }
                });

                ui.separator();

                if ui
                    .add_enabled(state.history.can_undo(), egui::Button::new("Undo"))
                    .clicked()
                {
                    state.history.undo(&mut state.puppet);
                }
                if ui
                    .add_enabled(state.history.can_redo(), egui::Button::new("Redo"))
                    .clicked()
                {
                    state.history.redo(&mut state.puppet);
                }

                ui.separator();

                ui.selectable_value(&mut state.mode, EditorMode::Rig, "Rig");
                ui.selectable_value(&mut state.mode, EditorMode::Mesh, "Mesh");
                ui.selectable_value(&mut state.mode, EditorMode::Test, "Test");

                ui.separator();

                ui.toggle_value(&mut state.show_nodes_panel, "Nodes");
                ui.toggle_value(&mut state.show_inspector_panel, "Inspect");
                ui.toggle_value(&mut state.show_params_panel, "Params");

                if ui.button("Reset Cam").clicked() {
                    state.camera.reset();
                }
            });
        });

        if let Some(msg) = &state.status_message {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(msg).small().weak());
            });
        }
    });
}
