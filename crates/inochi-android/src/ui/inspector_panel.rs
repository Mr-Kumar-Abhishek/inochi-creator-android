use inochi_core::{BlendMode, MeshData, NodeKind, UndoAction};

use crate::state::EditorState;

pub fn draw_inspector_panel(ctx: &egui::Context, state: &mut EditorState) {
    egui::SidePanel::right("inspector_panel")
        .resizable(true)
        .default_width(250.0)
        .show(ctx, |ui| {
            ui.heading("Inspector");
            ui.separator();

            let Some(sel_id) = state.selected_node else {
                ui.label("Select a node to inspect.");
                return;
            };

            let Some(node) = state.puppet.nodes.find_mut(sel_id) else {
                ui.label("Selected node not found.");
                return;
            };

            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Name:");
                    ui.text_edit_singleline(&mut node.name);
                });
                ui.checkbox(&mut node.enabled, "Enabled");
                ui.add(egui::DragValue::new(&mut node.zsort).speed(0.1).prefix("Z-Sort: "));

                ui.separator();
                ui.label(egui::RichText::new("Transform").strong());
                let before_t = node.transform.clone();

                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut node.transform.trans.x).speed(1.0).prefix("X: "));
                    ui.add(egui::DragValue::new(&mut node.transform.trans.y).speed(1.0).prefix("Y: "));
                });
                ui.add(
                    egui::Slider::new(&mut node.transform.rot.z, -std::f32::consts::PI..=std::f32::consts::PI)
                        .text("Rot Z"),
                );
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut node.transform.scale.x).speed(0.02).prefix("SX: "));
                    ui.add(egui::DragValue::new(&mut node.transform.scale.y).speed(0.02).prefix("SY: "));
                });

                if node.transform != before_t {
                    state.history.push(UndoAction::SetTransform {
                        node_id: sel_id,
                        before: before_t,
                        after: node.transform.clone(),
                    });
                }

                if let NodeKind::Part(ref mut part) = node.kind {
                    ui.separator();
                    ui.label(egui::RichText::new("Part").strong());
                    ui.add(egui::Slider::new(&mut part.opacity, 0.0..=1.0).text("Opacity"));

                    egui::ComboBox::from_label("Blend")
                        .selected_text(format!("{:?}", part.blend_mode))
                        .show_ui(ui, |ui| {
                            for &bm in BlendMode::ALL {
                                ui.selectable_value(&mut part.blend_mode, bm, format!("{bm:?}"));
                            }
                        });

                    let mut rgb = [part.tint.x, part.tint.y, part.tint.z];
                    if ui.color_edit_button_rgb(&mut rgb).changed() {
                        part.tint = glam::Vec3::from_array(rgb);
                    }

                    ui.separator();
                    ui.label(egui::RichText::new("Mesh Tools").strong());
                    ui.label(format!(
                        "Vertices: {}, Triangles: {}",
                        part.mesh.verts.len(),
                        part.mesh.indices.len() / 3
                    ));
                    if ui.button("Generate 4x4 Grid").clicked() {
                        let (min, max) = part.mesh.bounds();
                        let size = (max - min).max(glam::Vec2::splat(64.0));
                        let before = part.mesh.clone();
                        part.mesh = MeshData::grid(size.x, size.y, 4, 4);
                        state.history.push(UndoAction::SetMesh {
                            node_id: sel_id,
                            before,
                            after: part.mesh.clone(),
                        });
                    }
                    if ui.button("Auto-Triangulate (Delaunay)").clicked() {
                        let before = part.mesh.clone();
                        part.mesh.auto_triangulate();
                        state.history.push(UndoAction::SetMesh {
                            node_id: sel_id,
                            before,
                            after: part.mesh.clone(),
                        });
                    }
                    if ui.button("Reset Quad").clicked() {
                        let (min, max) = part.mesh.bounds();
                        let size = (max - min).max(glam::Vec2::splat(64.0));
                        let before = part.mesh.clone();
                        part.mesh = MeshData::quad(size.x, size.y);
                        state.history.push(UndoAction::SetMesh {
                            node_id: sel_id,
                            before,
                            after: part.mesh.clone(),
                        });
                    }
                }
            });
        });
}
