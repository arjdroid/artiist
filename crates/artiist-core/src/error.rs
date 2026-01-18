//! Error types for the Artiist core library

use thiserror::Error;

/// Result type alias using our custom Error type
pub type Result<T> = std::result::Result<T, Error>;

/// Error types that can occur during ASCII art conversion
#[derive(Error, Debug)]
pub enum Error {
    /// Image loading or decoding failed
    #[error("Image error: {0}")]
    Image(#[from] image::ImageError),

    /// Invalid configuration provided
    #[error("Invalid configuration: {0}")]
    InvalidConfig(String),

    /// Typst rendering failed
    #[error("Typst rendering error: {0}")]
    TypstRender(String),

    /// I/O error
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// Generic error
    #[error("{0}")]
    Other(String),
}

impl From<String> for Error {
    fn from(s: String) -> Self {
        Error::Other(s)
    }
}

impl From<&str> for Error {
    fn from(s: &str) -> Self {
        Error::Other(s.to_string())
    }
}
