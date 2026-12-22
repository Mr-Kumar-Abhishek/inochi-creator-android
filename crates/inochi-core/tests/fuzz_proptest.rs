//! Deterministic property-based fuzz tests (`proptest`) for `inochi-core`.

use glam::Vec2;
use inochi_core::fmt::MAGIC_BYTES;
use inochi_core::model::param::{evaluate_parameter, BindingValues};
use inochi_core::{
    import_psd, read_puppet, BindingTarget, DeformStack, InterpolateMode, MeshData, ParamBinding,
    Parameter,
};
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    #[test]
    fn fuzz_read_puppet_arbitrary_bytes(data in proptest::collection::vec(any::<u8>(), 0..2048)) {
        // Must never panic or abort on arbitrary binary inputs.
        let _ = read_puppet(&data);
    }

    #[test]
    fn fuzz_read_puppet_valid_magic_mutated_payload(payload in proptest::collection::vec(any::<u8>(), 0..2048)) {
        let mut buf = MAGIC_BYTES.to_vec();
        buf.extend_from_slice(&payload);
        let _ = read_puppet(&buf);
    }

    #[test]
    fn fuzz_import_psd_arbitrary_bytes(data in proptest::collection::vec(any::<u8>(), 0..2048)) {
        // Must never panic on malformed PSD streams.
        let _ = import_psd(&data);
    }

    #[test]
    fn fuzz_delaunay_triangulation_invariants(
        coords in proptest::collection::vec((-500.0f32..500.0f32, -500.0f32..500.0f32), 3..32)
    ) {
        let verts: Vec<Vec2> = coords.into_iter().map(|(x, y)| Vec2::new(x, y)).collect();
        let mut mesh = MeshData {
            uvs: vec![Vec2::ZERO; verts.len()],
            verts,
            indices: Vec::new(),
            origin: Vec2::ZERO,
        };
        mesh.auto_triangulate();
        prop_assert_eq!(mesh.indices.len() % 3, 0);
        for &idx in &mesh.indices {
            prop_assert!((idx as usize) < mesh.verts.len());
        }
    }

    #[test]
    fn fuzz_parameter_evaluation_always_finite(
        min_x in -100.0f32..0.0f32,
        max_x in 0.1f32..100.0f32,
        val_x in -200.0f32..200.0f32,
        k0 in -1000.0f32..1000.0f32,
        k1 in -1000.0f32..1000.0f32,
    ) {
        let mut p = Parameter::new_1d(1, "FuzzParam", min_x, max_x, 0.0);
        p.value.x = val_x;
        p.bindings.push(ParamBinding {
            node: 1,
            param_name: BindingTarget::TransformX,
            values: BindingValues::Scalar(vec![vec![k0], vec![k1]]),
            is_set: vec![vec![true], vec![true]],
            interpolate_mode: InterpolateMode::Linear,
        });
        let mut stack = DeformStack::default();
        evaluate_parameter(&p, &mut stack);
        let out = stack.transform_offsets.get(&1).unwrap().0[0];
        prop_assert!(out.is_finite());
    }
}
