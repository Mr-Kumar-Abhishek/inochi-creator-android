use inochi_core::{Node, NodeId, NodeKind};

use crate::state::EditorState;

pub fn draw_nodes_panel(ctx: &egui::Context, state: &mut EditorState) {
    egui::SidePanel::left("nodes_panel")
        .resizable(true)
        .default_width(220.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Nodes");
                if ui.button("+ Node").clicked() {
                    state.add_empty_node();
                }
                if ui.button("Del").clicked() {
                    state.delete_selected_node();
                }
            });
            ui.separator();

            egui::ScrollArea::vertical().show(ui, |ui| {
                let mut select_req: Option<NodeId> = None;
                let mut toggle_vis: Option<NodeId> = None;
                draw_node_tree(
                    ui,
                    &state.puppet.nodes,
                    state.selected_node,
                    &mut select_req,
                    &mut toggle_vis,
                );
                if let Some(id) = select_req {
                    state.selected_node = Some(id);
                    state.selected_vertex = None;
                }
                if let Some(id) = toggle_vis {
                    if let Some(n) = state.puppet.nodes.find_mut(id) {
                        n.enabled = !n.enabled;
                    }
                }
            });
        });
}

fn draw_node_tree(
    ui: &mut egui::Ui,
    node: &Node,
    selected: Option<NodeId>,
    select_req: &mut Option<NodeId>,
    toggle_vis: &mut Option<NodeId>,
) {
    let tag = match &node.kind {
        NodeKind::Node => "[N]",
        NodeKind::Part(_) => "[P]",
        NodeKind::Composite(_) => "[C]",
        NodeKind::Mask { .. } => "[M]",
        NodeKind::MeshGroup { .. } => "[G]",
        NodeKind::SimplePhysics(_) => "[Ph]",
        NodeKind::Camera { .. } => "[Cam]",
    };

    let is_selected = selected == Some(node.uuid);
    let label = format!("{tag} {}", node.name);

    let header = ui.horizontal(|ui| {
        let vis_label = if node.enabled { "👁" } else { "—" };
        if ui.small_button(vis_label).clicked() {
            *toggle_vis = Some(node.uuid);
        }
        if ui.selectable_label(is_selected, label).clicked() {
            *select_req = Some(node.uuid);
        }
    });
    let _ = header;

    if !node.children.is_empty() {
        ui.indent(node.uuid, |ui| {
            for child in &node.children {
                draw_node_tree(ui, child, selected, select_req, toggle_vis);
            }
        });
    }
}
