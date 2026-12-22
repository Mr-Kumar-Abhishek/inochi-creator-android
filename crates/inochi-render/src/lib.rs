//! `wgpu`-based 2D puppet renderer for Inochi Creator Android.

pub mod camera;
pub mod renderer;

pub use camera::Camera2D;
pub use renderer::{OverlayOptions, PuppetRenderer};
