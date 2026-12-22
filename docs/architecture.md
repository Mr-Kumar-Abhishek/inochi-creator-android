# Architecture Guide

## System Overview

```mermaid
flowchart TD
    subgraph Android["Android APK (android/)"]
        Act["InochiActivity.kt (NativeActivity)\n• SAF ACTION_OPEN_DOCUMENT / CREATE_DOCUMENT\n• ContentResolver byte[] streaming\n• JNI callbacks"]
    end

    subgraph Rust["Rust Workspace (crates/)"]
        App["inochi-android (cdylib + rlib)\n• winit + android-activity\n• egui + egui-wgpu + egui-winit\n• 1-finger edit & 2-finger pinch/pan"]
        Render["inochi-render\n• wgpu (Vulkan / GLES3)\n• puppet.wgsl & overlay.wgsl\n• Camera2D & hit-testing"]
        Core["inochi-core (pure Rust)\n• .inp/.inx binary parser & writer\n• Puppet, Node, MeshData, Parameter, SimplePhysics\n• PSD/PNG importer & ActionStack"]
    end

    Act <-->|"JNI (openFilePicker / saveFilePicker)"| App
    App --> Render
    App --> Core
    Render --> Core
```

## Crate Responsibilities

1. **`crates/inochi-core`**: Platform-agnostic domain model, `.inp`/`.inx` binary serialization, Bowyer-Watson Delaunay triangulation, 1D/2D parameter interpolation, `SimplePhysics` pendulum solver, `.psd`/`.png` importers, and bounded `ActionStack` undo/redo. Zero OS/GPU dependencies so all unit, TDD, fuzz, and mutation tests run natively on any host.
2. **`crates/inochi-render`**: `wgpu` 2D renderer targeting Android Vulkan with automatic GLES3 fallback. Compiles `puppet.wgsl` and `overlay.wgsl` and validates them offline in `cargo test` via `naga`.
3. **`crates/inochi-android`**: Native Android entry point (`android_main`), `winit` `ApplicationHandler` managing `Resumed`/`Suspended` surface lifecycle, `egui` touch-friendly drawers, and the JNI bridge to `InochiActivity.kt`.
4. **`android/`**: Minimal Gradle 8.x Kotlin shell (`compileSdk = 35`, `minSdk = 26`, `arm64-v8a`) handling Android Storage Access Framework (SAF) file pickers without requiring broad storage permissions.

## `.inp` / `.inx` Binary Wire Format

| Offset / Field | Type | Description |
|---|---|---|
| Magic | `[u8; 8]` | `TRNSRTS\0` |
| JSON Length | `u32` (big-endian) | Byte length of UTF-8 puppet JSON |
| JSON Payload | `[u8; json_len]` | Serialized `Puppet` (`meta`, `physics`, `nodes`, `param`) |
| Texture Header | `[u8; 8]` | `TEX_SECT` |
| Slot Count | `u32` (big-endian) | Number of embedded texture slots |
| Per-Slot Entry | `u32` len + `u8` enc + `[u8; len]` | `enc`: `0 = PNG`, `1 = TGA`, `2 = BC7` |
| Extended Header (opt.) | `[u8; 8]` | `EXT_SECT` |
| Extended Count | `u32` (big-endian) | Number of `(name, blob)` sections |

All length fields in `read_puppet` are validated against remaining buffer bytes (`read_checked_vec`) before allocation to prevent OOM panics on malformed inputs.

## Touch & Surface Lifecycle

- **1-finger drag**: Moves selected node (`Rig` mode) or drags nearest mesh vertex (`Mesh` mode).
- **2-finger gesture**: Simultaneously pans (`new_mid - prev_mid`) and pinch-zooms (`new_dist / prev_dist`) around the gesture midpoint.
- **Android `Suspended` / `Resumed`**: Drops `GpuState` (`wgpu::Surface`) on `Suspended` and recreates it on `Resumed` to prevent Vulkan/EGL surface-loss crashes when switching apps.
