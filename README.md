# Inochi Creator for Android

Clean-room Rust + `wgpu` + `egui` Android port of [Inochi Creator](https://github.com/Inochi2D/inochi-creator) (2D VTuber / puppet rigging & animation editor) with `.inp` / `.inx` file format compatibility.

## Architecture

```
android/                    # Android Gradle + Kotlin NativeActivity shell (SAF file picker + JNI)
crates/
  inochi-core/              # Pure Rust core: .inp/.inx binary format, puppet graph, meshes, params, physics, PSD/PNG import, undo/redo
  inochi-render/            # wgpu 2D renderer (Vulkan / GLES3) + WGSL Part/Overlay shaders + Camera2D
  inochi-android/           # winit + android-activity + egui touch-first UI
```

## Features

- **Inochi2D v0.8.x `.inp` / `.inx` Compatibility**: Reads and writes `TRNSRTS\0` binary containers with JSON puppet graphs, `TEX_SECT` texture blobs, and `EXT_SECT` metadata.
- **PSD & PNG Import**: Import multi-layer `.psd` files or individual `.png` images into rigged `Part` nodes with auto-generated quad meshes.
- **Node & Mesh Editing**: Hierarchical node tree (`Node`, `Part`, `Composite`, `Mask`, `MeshGroup`, `SimplePhysics`, `Camera`), grid mesh generator, Bowyer-Watson Delaunay auto-triangulation, and vertex editing.
- **1D & 2D Parameter Rigging**: Bilinear/linear/nearest/stepped/cubic keypoint interpolation, `DeformStack` accumulation, and `SimplePhysics` pendulum simulation.
- **Touch-First Mobile UI**: Collapsible drawers, 1-finger edit, 2-finger pinch-zoom & pan, and native Android Storage Access Framework (SAF) file dialogs.

## Building & Testing

### Local Unit, TDD, Fuzz & Mutation Tests
```bash
# Run unit tests, TDD suite, proptest fuzzers, and mutation-killers
cargo test -p inochi-core
cargo test -p inochi-render
cargo check -p inochi-android

# Extended property-based fuzzing
PROPTEST_CASES=512 cargo test -p inochi-core --test fuzz_proptest

# Mutation testing (requires: cargo install --locked cargo-mutants)
cargo mutants -p inochi-core --timeout 60
```

### Developer Documentation
See [`docs/README.md`](docs/README.md) for:
- [Architecture Guide](docs/architecture.md)
- [SDLC Process](docs/sdlc.md)
- [Agile Sprints & Backlog](docs/agile-sprints.md)
- [TDD Guide & Traceability Matrix](docs/tdd-guide.md)
- [Fuzz & Mutation Testing Guide](docs/fuzz-and-mutation-testing.md)

### Android `arm64-v8a` APK (via `cargo-ndk` & Gradle)
Toolchains are pinned via [`rust-toolchain.toml`](rust-toolchain.toml) (`stable`) and [`.nvmrc`](.nvmrc) (Node `24` for `nvm use`).

```bash
rustup target add aarch64-linux-android
cargo install cargo-ndk
cargo ndk -t arm64-v8a --platform 26 -o android/app/src/main/jniLibs build --release -p inochi-android
cd android && gradle assembleDebug
```

Pre-built `arm64-v8a` APKs are also produced automatically by GitHub Actions on every push to `main`.
