pub mod png_import;
pub mod psd_import;

pub use png_import::import_png_as_part;
pub use psd_import::import_psd;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum IoError {
    #[error("image decode/encode error: {0}")]
    Image(#[from] image::ImageError),
    #[error("PSD parse error: {0}")]
    Psd(String),
}
