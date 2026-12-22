use crate::model::{MeshData, Node, NodeId, NodeKind, Puppet, Transform};

/// Reversible editor action stored in `ActionStack`.
#[derive(Debug, Clone)]
pub enum UndoAction {
    SetTransform {
        node_id: NodeId,
        before: Transform,
        after: Transform,
    },
    SetMesh {
        node_id: NodeId,
        before: MeshData,
        after: MeshData,
    },
    AddNode {
        parent_id: NodeId,
        node: Node,
    },
    RemoveNode {
        parent_id: NodeId,
        node: Node,
    },
}

/// Bounded undo/redo history stack.
#[derive(Debug, Default)]
pub struct ActionStack {
    undo_stack: Vec<UndoAction>,
    redo_stack: Vec<UndoAction>,
    max_len: usize,
}

impl ActionStack {
    pub fn new(max_len: usize) -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_len: max_len.max(1),
        }
    }

    pub fn push(&mut self, action: UndoAction) {
        self.redo_stack.clear();
        if self.undo_stack.len() >= self.max_len {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(action);
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }

    pub fn undo(&mut self, puppet: &mut Puppet) -> bool {
        let Some(action) = self.undo_stack.pop() else {
            return false;
        };
        apply_action(puppet, &action, true);
        self.redo_stack.push(action);
        true
    }

    pub fn redo(&mut self, puppet: &mut Puppet) -> bool {
        let Some(action) = self.redo_stack.pop() else {
            return false;
        };
        apply_action(puppet, &action, false);
        self.undo_stack.push(action);
        true
    }
}

fn apply_action(puppet: &mut Puppet, action: &UndoAction, reverse: bool) {
    match action {
        UndoAction::SetTransform {
            node_id,
            before,
            after,
        } => {
            if let Some(node) = puppet.nodes.find_mut(*node_id) {
                node.transform = if reverse {
                    before.clone()
                } else {
                    after.clone()
                };
            }
        }
        UndoAction::SetMesh {
            node_id,
            before,
            after,
        } => {
            if let Some(node) = puppet.nodes.find_mut(*node_id) {
                let target = if reverse { before } else { after };
                match &mut node.kind {
                    NodeKind::Part(part) => part.mesh = target.clone(),
                    NodeKind::Mask { mesh } | NodeKind::MeshGroup { mesh } => {
                        *mesh = target.clone()
                    }
                    _ => {}
                }
            }
        }
        UndoAction::AddNode { parent_id, node } => {
            if reverse {
                puppet.nodes.remove_descendant(node.uuid);
            } else if let Some(parent) = puppet.nodes.find_mut(*parent_id) {
                parent.children.push(node.clone());
            }
        }
        UndoAction::RemoveNode { parent_id, node } => {
            if reverse {
                if let Some(parent) = puppet.nodes.find_mut(*parent_id) {
                    parent.children.push(node.clone());
                }
            } else {
                puppet.nodes.remove_descendant(node.uuid);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    #[test]
    fn undo_redo_restores_transform() {
        let mut puppet = Puppet::new_demo();
        let mut stack = ActionStack::new(32);

        let before = puppet.nodes.find(2).unwrap().transform.clone();
        let mut after = before.clone();
        after.trans = Vec3::new(42.0, -15.0, 0.0);

        puppet.nodes.find_mut(2).unwrap().transform = after.clone();
        stack.push(UndoAction::SetTransform {
            node_id: 2,
            before: before.clone(),
            after: after.clone(),
        });

        assert!(stack.undo(&mut puppet));
        assert_eq!(puppet.nodes.find(2).unwrap().transform, before);
        assert!(stack.redo(&mut puppet));
        assert_eq!(puppet.nodes.find(2).unwrap().transform, after);
    }
}
