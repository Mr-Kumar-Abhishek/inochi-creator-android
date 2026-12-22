use std::collections::HashMap;

use glam::Vec2;
use inochi_core::{
    import_png_as_part, import_psd, read_puppet, write_puppet, ActionStack, Node, NodeId,
    NodeKind, Puppet, Transform, UndoAction,
};
use inochi_render::Camera2D;

/// Active editor mode in the mobile toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EditorMode {
    #[default]
    Rig,
    Mesh,
    Test,
}

/// Request code tags passed through Android SAF `startActivityForResult`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum FileRequestKind {
    OpenPuppet = 1001,
    ImportPsd = 1002,
    ImportPng = 1003,
}

impl FileRequestKind {
    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            1001 => Some(Self::OpenPuppet),
            1002 => Some(Self::ImportPsd),
            1003 => Some(Self::ImportPng),
            _ => None,
        }
    }
}

/// File I/O events delivered asynchronously from Android SAF / JNI.
#[derive(Debug, Clone)]
pub enum FileEvent {
    Opened {
        kind: FileRequestKind,
        name: String,
        bytes: Vec<u8>,
    },
    Saved {
        ok: bool,
        message: String,
    },
    Error(String),
}

/// Central editor state shared across the `egui` panels and `wgpu` viewport.
pub struct EditorState {
    pub puppet: Puppet,
    pub camera: Camera2D,
    pub history: ActionStack,
    pub mode: EditorMode,
    pub selected_node: Option<NodeId>,
    pub selected_vertex: Option<usize>,

    // Collapsible mobile drawers
    pub show_nodes_panel: bool,
    pub show_inspector_panel: bool,
    pub show_params_panel: bool,

    // Live test simulation
    pub physics_enabled: bool,

    // Status toast banner
    pub status_message: Option<String>,
    pub needs_texture_sync: bool,

    // Active touch points for 1-finger edit vs 2-finger pinch-zoom/pan
    pub active_touches: HashMap<u64, Vec2>,
    pub drag_start_transform: Option<(NodeId, Transform)>,
}

impl Default for EditorState {
    fn default() -> Self {
        let puppet = Puppet::new_demo();
        let selected_node = puppet.nodes.children.first().map(|n| n.uuid);
        Self {
            puppet,
            camera: Camera2D::default(),
            history: ActionStack::new(64),
            mode: EditorMode::Rig,
            selected_node,
            selected_vertex: None,
            show_nodes_panel: false,
            show_inspector_panel: false,
            show_params_panel: false,
            physics_enabled: true,
            status_message: Some("Welcome to Inochi Creator Android".to_string()),
            needs_texture_sync: true,
            active_touches: HashMap::new(),
            drag_start_transform: None,
        }
    }
}

impl EditorState {
    pub fn load_new_empty(&mut self) {
        self.puppet = Puppet::new_empty();
        self.selected_node = Some(self.puppet.nodes.uuid);
        self.selected_vertex = None;
        self.history.clear();
        self.needs_texture_sync = true;
        self.status_message = Some("Created new empty puppet".to_string());
    }

    pub fn load_demo(&mut self) {
        self.puppet = Puppet::new_demo();
        self.selected_node = self.puppet.nodes.children.first().map(|n| n.uuid);
        self.selected_vertex = None;
        self.history.clear();
        self.needs_texture_sync = true;
        self.status_message = Some("Loaded demo puppet".to_string());
    }

    pub fn handle_file_event(&mut self, ev: FileEvent) {
        match ev {
            FileEvent::Opened { kind, name, bytes } => match kind {
                FileRequestKind::OpenPuppet => match read_puppet(&bytes) {
                    Ok(p) => {
                        self.puppet = p;
                        self.selected_node = self.puppet.nodes.children.first().map(|n| n.uuid);
                        self.selected_vertex = None;
                        self.history.clear();
                        self.needs_texture_sync = true;
                        self.camera.reset();
                        self.status_message = Some(format!("Opened {name}"));
                    }
                    Err(e) => {
                        self.status_message = Some(format!("Failed to open {name}: {e}"));
                    }
                },
                FileRequestKind::ImportPsd => match import_psd(&bytes) {
                    Ok(p) => {
                        self.puppet = p;
                        self.selected_node = self.puppet.nodes.children.first().map(|n| n.uuid);
                        self.selected_vertex = None;
                        self.history.clear();
                        self.needs_texture_sync = true;
                        self.camera.reset();
                        self.status_message = Some(format!("Imported PSD: {name}"));
                    }
                    Err(e) => {
                        self.status_message = Some(format!("PSD import failed: {e}"));
                    }
                },
                FileRequestKind::ImportPng => {
                    let clean_name = name.trim_end_matches(".png").to_string();
                    match import_png_as_part(&mut self.puppet, clean_name, &bytes) {
                        Ok(id) => {
                            if let Some(node) = self.puppet.nodes.find(id).cloned() {
                                self.history.push(UndoAction::AddNode {
                                    parent_id: self.puppet.nodes.uuid,
                                    node,
                                });
                            }
                            self.selected_node = Some(id);
                            self.needs_texture_sync = true;
                            self.status_message = Some(format!("Imported PNG: {name}"));
                        }
                        Err(e) => {
                            self.status_message = Some(format!("PNG import failed: {e}"));
                        }
                    }
                }
            },
            FileEvent::Saved { ok, message } => {
                self.status_message = Some(if ok {
                    format!("Saved: {message}")
                } else {
                    format!("Save failed: {message}")
                });
            }
            FileEvent::Error(err) => {
                self.status_message = Some(err);
            }
        }
    }

    pub fn serialize_puppet_bytes(&self) -> Result<Vec<u8>, String> {
        write_puppet(&self.puppet).map_err(|e| e.to_string())
    }

    pub fn add_empty_node(&mut self) {
        let parent_id = self.selected_node.unwrap_or(self.puppet.nodes.uuid);
        let id = self.puppet.next_node_id();
        let node = Node::new(id, format!("Node {id}"), NodeKind::Node);
        if let Some(parent) = self.puppet.nodes.find_mut(parent_id) {
            parent.children.push(node.clone());
            self.history.push(UndoAction::AddNode { parent_id, node });
            self.selected_node = Some(id);
        }
    }

    pub fn delete_selected_node(&mut self) {
        let Some(sel) = self.selected_node else {
            return;
        };
        if sel == self.puppet.nodes.uuid {
            self.status_message = Some("Cannot delete Root node".to_string());
            return;
        }
        if let Some(removed) = self.puppet.nodes.remove_descendant(sel) {
            self.history.push(UndoAction::RemoveNode {
                parent_id: self.puppet.nodes.uuid,
                node: removed,
            });
            self.selected_node = Some(self.puppet.nodes.uuid);
            self.selected_vertex = None;
        }
    }
}
