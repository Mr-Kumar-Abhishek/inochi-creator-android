//! Precision boundary, sign, and operator tests specifically designed to kill
//! surviving mutants under `cargo-mutants`.

use glam::{Vec2, Vec3};
use inochi_core::model::param::{evaluate_parameter, BindingValues};
use inochi_core::{
    ActionStack, BindingTarget, DeformStack, InterpolateMode, MeshData, Node, NodeKind,
    ParamBinding, Parameter, PartData, Puppet, SimplePhysicsData, SimplePhysicsMapMode,
    SimplePhysicsState, Transform, UndoAction,
};

#[test]
fn kill_transform_sign_and_order_mutants() {
    let t = Transform {
        trans: Vec3::new(10.0, -20.0, 3.0),
        rot: Vec3::new(0.0, 0.0, std::f32::consts::FRAC_PI_2),
        scale: Vec2::new(2.0, 3.0),
        pixel_snap: false,
    };
    // Local point (1, 0, 0) -> scale (2, 0, 0) -> rotZ(+pi/2) -> (0, 2, 0) -> trans -> (10, -18, 3)
    let p = t.to_matrix().transform_point3(Vec3::new(1.0, 0.0, 0.0));
    assert!((p.x - 10.0).abs() < 1e-4);
    assert!((p.y - (-18.0)).abs() < 1e-4);
    assert!((p.z - 3.0).abs() < 1e-4);
}

#[test]
fn kill_mesh_bounds_and_uv_mutants() {
    let empty = MeshData {
        verts: Vec::new(),
        uvs: Vec::new(),
        indices: Vec::new(),
        origin: Vec2::ZERO,
    };
    assert_eq!(empty.bounds(), (Vec2::ZERO, Vec2::ZERO));

    let mut m = MeshData::quad(100.0, 200.0);
    // Point at (-25, 50) -> u = (-25 - (-50)) / 100 = 0.25, v = (50 - (-100)) / 200 = 0.75
    let idx = m.add_vertex(Vec2::new(-25.0, 50.0));
    assert!((m.uvs[idx].x - 0.25).abs() < 1e-5);
    assert!((m.uvs[idx].y - 0.75).abs() < 1e-5);

    // Out-of-bounds remove_vertex must be a safe no-op
    let before_len = m.verts.len();
    m.remove_vertex(999);
    assert_eq!(m.verts.len(), before_len);
}

#[test]
fn kill_parameter_axis_bracket_and_deform_stack_mutants() {
    let mut p = Parameter::new_1d(1, "Multi", 0.0, 10.0, 5.0);
    p.axis_points = [vec![0.0, 0.4, 1.0], vec![0.0]];
    p.bindings.push(ParamBinding {
        node: 2,
        param_name: BindingTarget::TransformY,
        values: BindingValues::Scalar(vec![vec![0.0], vec![40.0], vec![100.0]]),
        is_set: vec![vec![true], vec![true], vec![true]],
        interpolate_mode: InterpolateMode::Linear,
    });

    // Test exact lower clamp, interior first segment, interior second segment, upper clamp
    for (val, expected) in [(0.0, 0.0), (2.0, 20.0), (7.0, 70.0), (10.0, 100.0)] {
        p.value.x = val;
        let mut stack = DeformStack::default();
        evaluate_parameter(&p, &mut stack);
        let got = stack.transform_offsets[&2].0[1];
        assert!(
            (got - expected).abs() < 1e-3,
            "val={val}: expected {expected}, got {got}"
        );
    }

    // Verify every scalar BindingTarget writes to its distinct slot
    let mut stack = DeformStack::default();
    stack.add_scalar(5, &BindingTarget::TransformX, 1.0);
    stack.add_scalar(5, &BindingTarget::TransformY, 2.0);
    stack.add_scalar(5, &BindingTarget::TransformZ, 3.0);
    stack.add_scalar(5, &BindingTarget::RotX, 4.0);
    stack.add_scalar(5, &BindingTarget::RotY, 5.0);
    stack.add_scalar(5, &BindingTarget::RotZ, 6.0);
    stack.add_scalar(5, &BindingTarget::ScaleX, 7.0);
    stack.add_scalar(5, &BindingTarget::ScaleY, 8.0);
    assert_eq!(
        stack.transform_offsets[&5],
        ([1.0, 2.0, 3.0], [4.0, 5.0, 6.0], [7.0, 8.0])
    );

    // Verify Deform accumulation sums offsets
    stack.add_deform(5, &[Vec2::new(1.0, 2.0)]);
    stack.add_deform(5, &[Vec2::new(3.0, -5.0)]);
    assert_eq!(stack.vertex_deforms[&5], vec![Vec2::new(4.0, -3.0)]);
}

#[test]
fn kill_action_stack_empty_and_mesh_undo_mutants() {
    let mut puppet = Puppet::new_demo();
    let mut stack = ActionStack::new(4);
    assert!(!stack.can_undo());
    assert!(!stack.can_redo());
    assert!(!stack.undo(&mut puppet));
    assert!(!stack.redo(&mut puppet));

    let before_mesh = match &puppet.nodes.find(2).unwrap().kind {
        NodeKind::Part(p) => p.mesh.clone(),
        _ => unreachable!(),
    };
    let after_mesh = MeshData::quad(50.0, 50.0);
    if let Some(Node {
        kind: NodeKind::Part(p),
        ..
    }) = puppet.nodes.find_mut(2)
    {
        p.mesh = after_mesh.clone();
    }
    stack.push(UndoAction::SetMesh {
        node_id: 2,
        before: before_mesh.clone(),
        after: after_mesh.clone(),
    });
    assert!(stack.can_undo());
    assert!(stack.undo(&mut puppet));
    if let NodeKind::Part(p) = &puppet.nodes.find(2).unwrap().kind {
        assert_eq!(p.mesh, before_mesh);
    }
    assert!(stack.can_redo());
    assert!(stack.redo(&mut puppet));
    if let NodeKind::Part(p) = &puppet.nodes.find(2).unwrap().kind {
        assert_eq!(p.mesh, after_mesh);
    }

    // Test MeshGroup SetMesh undo/redo
    let mg_before = MeshData::quad(10.0, 10.0);
    let mg_after = MeshData::quad(30.0, 30.0);
    puppet.nodes.children.push(Node::new(
        50,
        "MG",
        NodeKind::MeshGroup {
            mesh: mg_after.clone(),
        },
    ));
    stack.push(UndoAction::SetMesh {
        node_id: 50,
        before: mg_before.clone(),
        after: mg_after.clone(),
    });
    assert!(stack.undo(&mut puppet));
    if let NodeKind::MeshGroup { mesh } = &puppet.nodes.find(50).unwrap().kind {
        assert_eq!(mesh, &mg_before);
    }

    // Verify clear() empties both stacks
    stack.clear();
    assert!(!stack.can_undo());
    assert!(!stack.can_redo());
}

#[test]
fn kill_parameter_degenerate_span_mutants() {
    let mut p = Parameter::new_2d(1, "ZeroSpan", Vec2::new(5.0, 5.0), Vec2::new(5.0, 10.0), Vec2::new(5.0, 5.0));
    p.value = Vec2::new(5.0, 7.5);
    let norm = p.normalized_value();
    assert_eq!(norm.x, 0.0);
    assert!((norm.y - 0.5).abs() < 1e-5);
}

#[test]
fn kill_physics_first_step_and_displacement_mutants() {
    let cfg = SimplePhysicsData {
        length: 100.0,
        map_mode: SimplePhysicsMapMode::AngleLength,
        ..Default::default()
    };
    let mut st = SimplePhysicsState::default();
    let first = st.step(&cfg, Vec2::ZERO, 1.0 / 60.0);
    assert_eq!(first, Vec2::ZERO);
    assert!(st.initialized);

    // Move anchor sharply to the right -> pendulum angle must become non-zero
    let second = st.step(&cfg, Vec2::new(50.0, 0.0), 1.0 / 60.0);
    assert!(second.x.abs() > 0.1);
}

#[test]
fn kill_puppet_next_ids_and_part_defaults() {
    let p = Puppet::new_demo();
    assert_eq!(p.next_node_id(), 3);
    assert_eq!(p.next_param_id(), 2);
    let def = PartData::default();
    assert_eq!(def.opacity, 1.0);
    assert_eq!(def.tint, Vec3::ONE);
}
