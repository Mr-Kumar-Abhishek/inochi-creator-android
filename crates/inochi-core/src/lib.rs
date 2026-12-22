//! Pure-Rust core engine for Inochi Creator Android.
//!
//! Provides Inochi2D v0.8.x `.inp`/`.inx` binary serialization, puppet node
//! hierarchy, 2D mesh triangulation, 1D/2D parameter interpolation & `DeformStack`,
//! `SimplePhysics` solver, PSD/PNG importers, and undo/redo `ActionStack`.

pub mod fmt;
pub mod history;
pub mod io;
pub mod model;

pub use fmt::{read_puppet, write_puppet, FmtError};
pub use history::{ActionStack, UndoAction};
pub use io::{import_png_as_part, import_psd, IoError};
pub use model::{
    BindingTarget, BlendMode, DeformStack, InterpolateMode, MaskBinding, MaskMode, MeshData,
    Node, NodeId, NodeKind, ParamBinding, Parameter, PartData, Puppet, PuppetMeta, PuppetPhysics,
    SimplePhysicsData, SimplePhysicsMapMode, SimplePhysicsModelType, SimplePhysicsState,
    TextureEncoding, TextureSlot, Transform,
};
