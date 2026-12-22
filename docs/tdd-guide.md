# TDD Guide & Requirement Traceability Matrix

## Red-Green-Refactor Workflow

1. **Red**: Add a new `#[test]` in `crates/inochi-core/tests/tdd_suite.rs` (or `crates/inochi-render/src/camera.rs`) named `req_<area>_<nn>_<behavior>` before touching production code. Confirm `cargo test` fails.
2. **Green**: Implement the minimal code in `inochi-core` / `inochi-render` to make the test pass.
3. **Refactor**: Clean up duplication, run `cargo test -p inochi-core && cargo test -p inochi-render`, and update the traceability matrix below.

## Requirement-to-Test Traceability Matrix

| Req ID | Requirement Summary | Test Function | File |
|---|---|---|---|
| `REQ-FMT-01` | Round-trip `.inp`/`.inx` puppet & multiple texture encodings | `req_fmt_01_roundtrip_full_puppet` | `tdd_suite.rs` |
| `REQ-FMT-02` | Reject truncated/adversarial length prefixes without OOM | `req_fmt_02_truncated_lengths_return_err` | `tdd_suite.rs` |
| `REQ-FMT-03` | Reject unknown texture encoding tags | `req_fmt_03_invalid_texture_encoding` | `tdd_suite.rs` |
| `REQ-FMT-04` | Reject missing `TEX_SECT` header | `req_fmt_04_missing_tex_section` | `tdd_suite.rs` |
| `REQ-FMT-05` | Preserve multiple `EXT_SECT` blobs on round-trip | `req_fmt_05_multi_ext_sect_roundtrip` | `tdd_suite.rs` |
| `REQ-FMT-06` | Initialize runtime parameter values to `defaults` on load | `req_fmt_06_param_defaults_initialized_on_load` | `tdd_suite.rs` |
| `REQ-MESH-01` | Generate centered quad mesh with `[0,1]` UVs | `req_mesh_01_quad_dimensions_and_uvs` | `tdd_suite.rs` |
| `REQ-MESH-02` | Generate subdivided `cols x rows` grid mesh | `req_mesh_02_grid_subdivision_counts` | `tdd_suite.rs` |
| `REQ-MESH-03` | Add/remove vertices with UV computation & retriangulation | `req_mesh_03_add_and_remove_vertex_retriangulates` | `tdd_suite.rs` |
| `REQ-MESH-04` | Delaunay triangulation produces valid triangle indices | `req_mesh_04_delaunay_invariants_on_point_cloud` | `tdd_suite.rs` |
| `REQ-NODE-01` | `lockToRoot` bypasses parent transforms | `req_node_01_lock_to_root_ignores_parent_transform` | `tdd_suite.rs` |
| `REQ-NODE-02` | `pixel_snap` rounds translation to integer pixels | `req_node_02_pixel_snap_rounds_translation` | `tdd_suite.rs` |
| `REQ-NODE-03` | Drawables sort back-to-front by `zsort` | `req_node_03_zsort_back_to_front_ordering` | `tdd_suite.rs` |
| `REQ-NODE-04` | Disabled subtrees are excluded from drawables | `req_node_04_disabled_subtree_excluded_from_drawables` | `tdd_suite.rs` |
| `REQ-NODE-05` | Deep descendant removal detaches node cleanly | `req_node_05_remove_descendant_deep` | `tdd_suite.rs` |
| `REQ-PARAM-01` | Evaluate `Nearest`, `Linear`, `Stepped`, `Cubic` modes | `req_param_01_all_interpolate_modes` | `tdd_suite.rs` |
| `REQ-PARAM-02` | 2D bilinear `DeformStack` vertex offset interpolation | `req_param_02_2d_bilinear_deform_stack` | `tdd_suite.rs` |
| `REQ-PARAM-03` | Opacity multiplier clamping `[0,1]` & accumulation | `req_param_03_opacity_clamping_and_multiplication` | `tdd_suite.rs` |
| `REQ-PARAM-04` | Normalized `[0,1]` ↔ `[min,max]` parameter mapping | `req_param_04_normalized_roundtrip` | `tdd_suite.rs` |
| `REQ-PHYS-01` | `Pendulum` & `SpringPendulum` across all 4 map modes | `req_phys_01_pendulum_and_spring_pendulum_all_map_modes` | `tdd_suite.rs` |
| `REQ-HIST-01` | `ActionStack` evicts oldest entry beyond capacity | `req_hist_01_bounded_capacity_eviction` | `tdd_suite.rs` |
| `REQ-HIST-02` | `ActionStack::push` clears redo history | `req_hist_02_redo_cleared_on_new_push` | `tdd_suite.rs` |
| `REQ-HIST-03` | Undo/redo restores `AddNode` and `SetMesh` | `req_hist_03_mesh_and_node_add_remove_undo_redo` | `tdd_suite.rs` |
| `REQ-CAM-01` | `Camera2D` screen↔world, pan, zoom anchor & clamping | `screen_world_roundtrip`, `zoom_around_point_keeps_world_anchor_and_clamps` | `camera.rs` |
| `REQ-SHD-01` | `puppet.wgsl` and `overlay.wgsl` pass `naga` validation | `wgsl_shaders_parse_and_validate` | `renderer.rs` |
| `REQ-PLAY-01..09` | Google Play Console API 36, 16 KB page size, `.aab`, icon, SAF, backup, ProGuard, privacy | `req_play_01`..`req_play_09` | `play_store_policy_tdd.rs` |
