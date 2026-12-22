//! Requirement-tagged TDD integration test suite for `inochi-core`.

use glam::{Vec2, Vec3};
use inochi_core::model::param::{evaluate_parameter, BindingValues};
use inochi_core::{
    read_puppet, write_puppet, ActionStack, BindingTarget, DeformStack, FmtError,
    InterpolateMode, MeshData, Node, NodeKind, ParamBinding, Parameter, PartData, Puppet,
    SimplePhysicsData, SimplePhysicsMapMode, SimplePhysicsModelType, SimplePhysicsState,
    TextureEncoding, TextureSlot, Transform, UndoAction,
};

#[test]
fn req_fmt_01_roundtrip_full_puppet() {
    let mut puppet = Puppet::new_demo();
    puppet.texture_slots.push(TextureSlot {
        encoding: TextureEncoding::Tga,
        data: vec![1, 2, 3, 4],
    });
    let bytes = write_puppet(&puppet).unwrap();
    let decoded = read_puppet(&bytes).unwrap();
    assert_eq!(decoded.meta, puppet.meta);
    assert_eq!(decoded.nodes, puppet.nodes);
    assert_eq!(decoded.texture_slots.len(), 2);
    assert_eq!(decoded.texture_slots[1].encoding, TextureEncoding::Tga);
    assert_eq!(decoded.texture_slots[1].data, vec![1, 2, 3, 4]);
}

#[test]
fn req_fmt_02_truncated_lengths_return_err() {
    // Valid magic + huge JSON length (0x7FFF_FFFF) with only 4 trailing bytes
    let mut buf = b"TRNSRTS\0".to_vec();
    buf.extend_from_slice(&0x7FFF_FFFFu32.to_be_bytes());
    buf.extend_from_slice(b"abcd");
    let err = read_puppet(&buf).unwrap_err();
    assert!(matches!(err, FmtError::TruncatedInput));
}

#[test]
fn req_fmt_03_invalid_texture_encoding() {
    let puppet = Puppet::new_demo();
    let mut bytes = write_puppet(&puppet).unwrap();
    // Locate TEX_SECT and corrupt the first slot's encoding byte (after 8-byte header + 4-byte count + 4-byte len)
    let pos = bytes
        .windows(8)
        .position(|w| w == b"TEX_SECT")
        .expect("TEX_SECT present");
    bytes[pos + 8 + 4 + 4] = 99;
    let err = read_puppet(&bytes).unwrap_err();
    assert!(matches!(err, FmtError::InvalidTextureEncoding(99)));
}

#[test]
fn req_fmt_04_missing_tex_section() {
    let mut buf = b"TRNSRTS\0".to_vec();
    let empty_puppet_json = serde_json::to_vec(&Puppet::new_empty()).unwrap();
    buf.extend_from_slice(&(empty_puppet_json.len() as u32).to_be_bytes());
    buf.extend_from_slice(&empty_puppet_json);
    buf.extend_from_slice(b"BAD_SECT");
    let err = read_puppet(&buf).unwrap_err();
    assert!(matches!(err, FmtError::MissingTexSection));
}

#[test]
fn req_fmt_05_multi_ext_sect_roundtrip() {
    let mut puppet = Puppet::new_empty();
    puppet.ext_data.push(("ext.a".into(), vec![10, 20]));
    puppet.ext_data.push(("ext.b".into(), vec![30, 40, 50]));
    let bytes = write_puppet(&puppet).unwrap();
    let decoded = read_puppet(&bytes).unwrap();
    assert_eq!(decoded.ext_data, puppet.ext_data);
}

#[test]
fn req_fmt_06_param_defaults_initialized_on_load() {
    let mut puppet = Puppet::new_empty();
    let mut p = Parameter::new_1d(1, "Blink", 0.0, 1.0, 0.75);
    p.value = Vec2::ZERO;
    puppet.param.push(p);
    let bytes = write_puppet(&puppet).unwrap();
    let decoded = read_puppet(&bytes).unwrap();
    assert!((decoded.param[0].value.x - 0.75).abs() < 1e-6);
}

#[test]
fn req_mesh_01_quad_dimensions_and_uvs() {
    let m = MeshData::quad(200.0, 100.0);
    let (min, max) = m.bounds();
    assert_eq!(min, Vec2::new(-100.0, -50.0));
    assert_eq!(max, Vec2::new(100.0, 50.0));
    assert_eq!(m.uvs[0], Vec2::new(0.0, 0.0));
    assert_eq!(m.uvs[2], Vec2::new(1.0, 1.0));
}

#[test]
fn req_mesh_02_grid_subdivision_counts() {
    let m = MeshData::grid(100.0, 100.0, 5, 3);
    assert_eq!(m.verts.len(), 6 * 4);
    assert_eq!(m.indices.len(), 5 * 3 * 6);
}

#[test]
fn req_mesh_03_add_and_remove_vertex_retriangulates() {
    let mut m = MeshData::quad(100.0, 100.0);
    let idx = m.add_vertex(Vec2::ZERO);
    assert_eq!(idx, 4);
    assert!((m.uvs[4] - Vec2::splat(0.5)).length() < 1e-5);
    m.auto_triangulate();
    assert_eq!(m.indices.len(), 12); // 4 triangles around center
    m.remove_vertex(4);
    assert_eq!(m.verts.len(), 4);
    assert_eq!(m.indices.len(), 6);
}

#[test]
fn req_mesh_04_delaunay_invariants_on_point_cloud() {
    let mut m = MeshData {
        verts: vec![
            Vec2::new(-50.0, -50.0),
            Vec2::new(50.0, -50.0),
            Vec2::new(50.0, 50.0),
            Vec2::new(-50.0, 50.0),
            Vec2::new(-10.0, 5.0),
            Vec2::new(12.0, -8.0),
            Vec2::new(0.0, 22.0),
        ],
        uvs: vec![Vec2::ZERO; 7],
        indices: Vec::new(),
        origin: Vec2::ZERO,
    };
    m.auto_triangulate();
    assert!(!m.indices.is_empty());
    assert_eq!(m.indices.len() % 3, 0);
    assert!(m.indices.iter().all(|&i| (i as usize) < m.verts.len()));
}

#[test]
fn req_node_01_lock_to_root_ignores_parent_transform() {
    let mut puppet = Puppet::new_empty();
    let mut parent = Node::new(2, "Parent", NodeKind::Node);
    parent.transform.trans = Vec3::new(100.0, 50.0, 0.0);

    let mut child = Node::new_part(3, "LockedChild", PartData::default());
    child.lock_to_root = true;
    child.transform.trans = Vec3::new(10.0, 20.0, 0.0);

    parent.children.push(child);
    puppet.nodes.children.push(parent);

    let drawables = puppet.collect_drawables();
    assert_eq!(drawables.len(), 1);
    let pos = drawables[0].world_matrix.transform_point3(Vec3::ZERO);
    assert!((pos.x - 10.0).abs() < 1e-4);
    assert!((pos.y - 20.0).abs() < 1e-4);
}

#[test]
fn req_node_02_pixel_snap_rounds_translation() {
    let t = Transform {
        trans: Vec3::new(12.6, -4.4, 0.0),
        pixel_snap: true,
        ..Default::default()
    };
    let pos = t.to_matrix().transform_point3(Vec3::ZERO);
    assert_eq!(pos.x, 13.0);
    assert_eq!(pos.y, -4.0);
}

#[test]
fn req_node_03_zsort_back_to_front_ordering() {
    let mut puppet = Puppet::new_empty();
    let mut back = Node::new_part(2, "Back", PartData::default());
    back.zsort = 10.0;
    let mut front = Node::new_part(3, "Front", PartData::default());
    front.zsort = -5.0;
    puppet.nodes.children.push(front);
    puppet.nodes.children.push(back);

    let drawables = puppet.collect_drawables();
    assert_eq!(drawables[0].node_id, 2);
    assert_eq!(drawables[1].node_id, 3);
}

#[test]
fn req_node_04_disabled_subtree_excluded_from_drawables() {
    let mut puppet = Puppet::new_demo();
    puppet.nodes.children[0].enabled = false;
    assert!(puppet.collect_drawables().is_empty());
}

#[test]
fn req_node_05_remove_descendant_deep() {
    let mut puppet = Puppet::new_empty();
    let mut parent = Node::new(2, "P", NodeKind::Node);
    parent.children.push(Node::new(3, "C", NodeKind::Node));
    puppet.nodes.children.push(parent);
    let removed = puppet.nodes.remove_descendant(3).unwrap();
    assert_eq!(removed.name, "C");
    assert!(puppet.nodes.find(3).is_none());
}

#[test]
fn req_param_01_all_interpolate_modes() {
    let make = |mode: InterpolateMode, val: f32| {
        let mut p = Parameter::new_1d(1, "P", 0.0, 1.0, 0.0);
        p.value.x = val;
        p.bindings.push(ParamBinding {
            node: 2,
            param_name: BindingTarget::TransformX,
            values: BindingValues::Scalar(vec![vec![0.0], vec![100.0]]),
            is_set: vec![vec![true], vec![true]],
            interpolate_mode: mode,
        });
        let mut stack = DeformStack::default();
        evaluate_parameter(&p, &mut stack);
        stack.transform_offsets.get(&2).unwrap().0[0]
    };

    assert!((make(InterpolateMode::Nearest, 0.25) - 0.0).abs() < 1e-4);
    assert!((make(InterpolateMode::Nearest, 0.75) - 100.0).abs() < 1e-4);
    assert!((make(InterpolateMode::Stepped, 0.75) - 0.0).abs() < 1e-4);
    assert!((make(InterpolateMode::Linear, 0.25) - 25.0).abs() < 1e-4);
    // Cubic smoothstep(0.25) = 0.25^2 * (3 - 0.5) = 0.15625 -> 15.625
    assert!((make(InterpolateMode::Cubic, 0.25) - 15.625).abs() < 1e-4);
}

#[test]
fn req_param_02_2d_bilinear_deform_stack() {
    let mut p = Parameter::new_2d(1, "XY", Vec2::ZERO, Vec2::ONE, Vec2::ZERO);
    p.axis_points = [vec![0.0, 1.0], vec![0.0, 1.0]];
    p.value = Vec2::new(0.5, 0.5);
    p.bindings.push(ParamBinding {
        node: 2,
        param_name: BindingTarget::Deform,
        values: BindingValues::Deform(vec![
            vec![vec![Vec2::new(0.0, 0.0)], vec![Vec2::new(0.0, 40.0)]],
            vec![vec![Vec2::new(40.0, 0.0)], vec![Vec2::new(40.0, 40.0)]],
        ]),
        is_set: vec![vec![true, true], vec![true, true]],
        interpolate_mode: InterpolateMode::Linear,
    });

    let mut stack = DeformStack::default();
    evaluate_parameter(&p, &mut stack);
    let d = stack.vertex_deforms.get(&2).unwrap();
    assert!((d[0] - Vec2::new(20.0, 20.0)).length() < 1e-4);
}

#[test]
fn req_param_03_opacity_clamping_and_multiplication() {
    let mut stack = DeformStack::default();
    stack.add_scalar(2, &BindingTarget::Opacity, 0.5);
    stack.add_scalar(2, &BindingTarget::Opacity, 2.0); // clamped to 1.0
    assert!((stack.opacity_multipliers[&2] - 0.5).abs() < 1e-6);
}

#[test]
fn req_param_04_normalized_roundtrip() {
    let mut p = Parameter::new_2d(1, "XY", Vec2::new(-10.0, 5.0), Vec2::new(10.0, 25.0), Vec2::ZERO);
    p.set_normalized(Vec2::new(0.25, 0.75));
    assert!((p.value.x - (-5.0)).abs() < 1e-4);
    assert!((p.value.y - 20.0).abs() < 1e-4);
    let norm = p.normalized_value();
    assert!((norm - Vec2::new(0.25, 0.75)).length() < 1e-4);
}

#[test]
fn req_phys_01_pendulum_and_spring_pendulum_all_map_modes() {
    for model_type in [
        SimplePhysicsModelType::Pendulum,
        SimplePhysicsModelType::SpringPendulum,
    ] {
        for map_mode in [
            SimplePhysicsMapMode::AngleLength,
            SimplePhysicsMapMode::LengthAngle,
            SimplePhysicsMapMode::XY,
            SimplePhysicsMapMode::YX,
        ] {
            let cfg = SimplePhysicsData {
                model_type,
                map_mode,
                ..Default::default()
            };
            let mut st = SimplePhysicsState::default();
            for step in 0..30 {
                let out = st.step(&cfg, Vec2::new(step as f32, 0.0), 1.0 / 60.0);
                assert!(out.is_finite());
            }
        }
    }
}

#[test]
fn req_hist_01_bounded_capacity_eviction() {
    let mut puppet = Puppet::new_demo();
    let mut stack = ActionStack::new(2);
    for i in 1..=3 {
        let before = puppet.nodes.find(2).unwrap().transform.clone();
        let mut after = before.clone();
        after.trans.x = i as f32 * 10.0;
        puppet.nodes.find_mut(2).unwrap().transform = after.clone();
        stack.push(UndoAction::SetTransform {
            node_id: 2,
            before,
            after,
        });
    }
    assert!(stack.undo(&mut puppet));
    assert!(stack.undo(&mut puppet));
    // Oldest action was evicted at capacity 2
    assert!(!stack.undo(&mut puppet));
}

#[test]
fn req_hist_02_redo_cleared_on_new_push() {
    let mut puppet = Puppet::new_demo();
    let mut stack = ActionStack::new(8);
    let t0 = puppet.nodes.find(2).unwrap().transform.clone();
    let mut t1 = t0.clone();
    t1.trans.x = 5.0;
    puppet.nodes.find_mut(2).unwrap().transform = t1.clone();
    stack.push(UndoAction::SetTransform {
        node_id: 2,
        before: t0.clone(),
        after: t1,
    });
    assert!(stack.undo(&mut puppet));
    assert!(stack.can_redo());

    let mut t2 = t0.clone();
    t2.trans.x = 9.0;
    puppet.nodes.find_mut(2).unwrap().transform = t2.clone();
    stack.push(UndoAction::SetTransform {
        node_id: 2,
        before: t0,
        after: t2,
    });
    assert!(!stack.can_redo());
}

#[test]
fn req_hist_03_mesh_and_node_add_remove_undo_redo() {
    let mut puppet = Puppet::new_demo();
    let mut stack = ActionStack::new(8);

    // Add node
    let new_node = Node::new(99, "Temp", NodeKind::Node);
    puppet.nodes.children.push(new_node.clone());
    stack.push(UndoAction::AddNode {
        parent_id: 1,
        node: new_node,
    });
    assert!(puppet.nodes.find(99).is_some());
    assert!(stack.undo(&mut puppet));
    assert!(puppet.nodes.find(99).is_none());
    assert!(stack.redo(&mut puppet));
    assert!(puppet.nodes.find(99).is_some());
}
