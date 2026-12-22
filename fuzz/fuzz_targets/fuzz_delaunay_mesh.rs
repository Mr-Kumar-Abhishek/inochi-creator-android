#![no_main]

use glam::Vec2;
use inochi_core::MeshData;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let mut verts = Vec::new();
    for chunk in data.chunks_exact(8).take(64) {
        let x = f32::from_le_bytes(chunk[0..4].try_into().unwrap());
        let y = f32::from_le_bytes(chunk[4..8].try_into().unwrap());
        if x.is_finite() && y.is_finite() {
            verts.push(Vec2::new(x.clamp(-1000.0, 1000.0), y.clamp(-1000.0, 1000.0)));
        }
    }
    if verts.len() >= 3 {
        let mut mesh = MeshData {
            uvs: vec![Vec2::ZERO; verts.len()],
            verts,
            indices: Vec::new(),
            origin: Vec2::ZERO,
        };
        mesh.auto_triangulate();
        assert_eq!(mesh.indices.len() % 3, 0);
        for &idx in &mesh.indices {
            assert!((idx as usize) < mesh.verts.len());
        }
    }
});
