# Agile Product Backlog & Sprint Runs

## Product Backlog

| ID | User Story | Points | Status | Sprint |
|---|---|---|---|---|
| `US-01` | As an artist, I can load and save `.inp`/`.inx` puppets compatible with Inochi2D v0.8.x | 5 | Done | Sprint 1 |
| `US-02` | As a rigger, I can edit node hierarchies, transforms, and meshes (quad/grid/Delaunay) | 8 | Done | Sprint 1 |
| `US-03` | As a rigger, I can evaluate 1D/2D parameters, `DeformStack`, and `SimplePhysics` | 8 | Done | Sprint 1 |
| `US-04` | As an artist, I can import `.psd` layers and `.png` images as rigged `Part`s | 5 | Done | Sprint 1 |
| `US-05` | As an Android user, I can view & interact with my puppet via `wgpu` + touch `egui` drawers | 8 | Done | Sprint 2 |
| `US-06` | As an Android user, I can open/save files via native Android SAF without storage permissions | 5 | Done | Sprint 2 |
| `US-07` | As a developer, I have automated `arm64-v8a` APK builds in GitHub Actions CI | 3 | Done | Sprint 2 |
| `US-08` | As a QA engineer, I have requirement-tagged TDD tests, `proptest` + `cargo-fuzz`, and `cargo-mutants` gates | 8 | Done | Sprint 3 |
| `US-09` | As a contributor, I have full developer docs (Architecture, SDLC, Sprints, TDD, Fuzz/Mutation) | 3 | Done | Sprint 3 |
| `US-10` | As a rigger, I can render stencil `Mask`/`DodgeMask` passes and `Composite` offscreen buffers | 8 | Backlog | Sprint 4 |
| `US-11` | As a rigger, I can record deform keypoints directly by dragging vertices in Parameter Edit mode | 8 | Backlog | Sprint 4 |

---

## Sprint 1 Run — Core Engine & `.inp`/`.inx` Foundation
- **Goal**: Build platform-agnostic `inochi-core` with `.inp`/`.inx` binary round-trip, mesh triangulation, parameter evaluation, physics, PSD/PNG import, and undo/redo.
- **Velocity**: 26 story points completed (`US-01`..`US-04`).
- **Execution Log**:
  - Implemented `fmt/mod.rs` (`TRNSRTS\0`, `TEX_SECT`, `EXT_SECT`).
  - Implemented `model/{puppet,node,mesh,param,physics}.rs`, `io/{psd,png}_import.rs`, `history.rs`.
  - Verified 8 core unit tests passing on Alpine `aarch64`.
- **Retrospective**: Keeping `inochi-core` free of `wgpu`/`winit`/Android dependencies allowed rapid local `cargo test` iteration on `aarch64` Linux.

---

## Sprint 2 Run — `wgpu` Renderer, Touch UI, Android SAF & CI
- **Goal**: Deliver a runnable `arm64-v8a` Android APK with `wgpu` rendering, touch-first `egui` drawers, and SAF file I/O.
- **Velocity**: 16 story points completed (`US-05`..`US-07`).
- **Execution Log**:
  - Implemented `inochi-render` (`Camera2D`, `PuppetRenderer`, `puppet.wgsl`, `overlay.wgsl`) with `naga` validation.
  - Implemented `inochi-android` (`InochiApp`, multi-touch 1-finger edit / 2-finger pinch-pan, `Nodes`/`Inspector`/`Params` drawers, JNI SAF bridge).
  - Created `android/` Gradle 8.x shell (`compileSdk = 35`, `minSdk = 26`, `InochiActivity.kt`).
  - Initialized `Mr-Kumar-Abhishek/inochi-creator-android` on GitHub; CI run `51182537253` passed `Rust Core & Shader Tests` and surfaced an invalid `taiki-e/install-action@cargo-ndk` ref in `Build arm64-v8a APK`.
- **Retrospective**: Action versions should be verified or replaced with standard `cargo install cargo-ndk --locked` cached by `Swatinem/rust-cache@v2`.

---

## Sprint 3 Run — Quality Engineering (TDD, Fuzzing, Mutation Testing & Docs)
- **Goal**: Fix APK CI, harden binary parsing against adversarial inputs, establish TDD traceability, add deterministic `proptest` + `cargo-fuzz` + `cargo-mutants` suites, and publish developer documentation.
- **Velocity**: 11 story points completed (`US-08`, `US-09`) + CI fix.
- **Execution Log**:
  - Hardened `fmt::read_puppet` with `read_checked_vec` and `FmtError::TruncatedInput` to prevent OOM on fuzzed length prefixes.
  - Added `tdd_suite.rs` (22 requirement-tagged integration tests), `fuzz_proptest.rs` (5 property fuzzers), `mutation_killers.rs`, `fuzz/` `libFuzzer` targets, and `mutants.toml`.
  - Added `camera.rs` mutation-killing tests in `inochi-render`.
  - Fixed `android-apk.yml` and added `quality-gates.yml` (`PROPTEST_CASES=512` + `cargo-mutants`).
  - Published `docs/` developer documentation suite.
- **Retrospective**: Combining `proptest` (runs on stable Rust in every `cargo test`) with `cargo-fuzz` (for continuous `libFuzzer` campaigns) and `cargo-mutants` gives strong regression protection without slowing down local development.
