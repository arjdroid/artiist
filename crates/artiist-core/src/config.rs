//! Configuration structures for ASCII art conversion

use serde::{Deserialize, Serialize};

/// Output format for the rendered ASCII art
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OutputFormat {
    /// PDF output via Typst
    Pdf,
    /// SVG output via Typst
    Svg,
    /// PNG output via Typst render
    Png,
    /// Raw ASCII text output
    Text,
}

/// Font selection for rendering
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Font {
    /// Inconsolata (default)
    Inconsolata,
    /// Noto Sans Mono
    NotoSansMono,
    /// Roboto Mono
    RobotoMono,
}

impl Default for Font {
    fn default() -> Self {
        Font::Inconsolata
    }
}

/// Configuration for ASCII art conversion
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AsciiConfig {
    /// Font to use for rendering
    pub font: Font,

    /// Width of each character cell in pixels
    pub cell_width: u32,

    /// Height of each character cell in pixels
    pub cell_height: u32,

    /// Global contrast enhancement exponent (typically 1.5-3.0)
    /// Higher values produce more dramatic contrast
    pub contrast_exponent: f32,

    /// Directional contrast enhancement exponent (typically 1.5-3.0)
    /// Uses external sampling circles to sharpen edges at cell boundaries
    #[serde(default = "default_directional_exponent")]
    pub directional_exponent: f32,

    /// Brightness threshold below which cells map to space (0.0-1.0)
    /// Cells where all sampling values are below this become spaces
    #[serde(default = "default_brightness_threshold")]
    pub brightness_threshold: f32,

    /// Output format (PDF or SVG)
    pub output_format: OutputFormat,
}

fn default_directional_exponent() -> f32 {
    2.0
}

fn default_brightness_threshold() -> f32 {
    0.05
}

impl Default for AsciiConfig {
    fn default() -> Self {
        Self {
            font: Font::default(),
            cell_width: 8,
            cell_height: 16,
            contrast_exponent: 2.0,
            directional_exponent: default_directional_exponent(),
            brightness_threshold: default_brightness_threshold(),
            output_format: OutputFormat::Text,
        }
    }
}
