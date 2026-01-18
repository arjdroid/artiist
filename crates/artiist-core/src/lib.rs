//! Artiist Core - Shape-aware ASCII art conversion library
//!
//! This library provides the core functionality for converting images to ASCII art
//! using a multi-dimensional shape vector approach for high-quality, edge-aware rendering.

pub mod config;
pub mod contrast;
pub mod error;
pub mod image;
pub mod lookup;
pub mod sampling;
pub mod shape;

pub use config::{AsciiConfig, OutputFormat};
pub use error::{Error, Result};

use contrast::enhance_full;
use image::{AsciiImage, Grid};
use lookup::CachedLookup;
use sampling::{sample_external, sample_internal};
use shape::ShapeTable;

/// Convert an image to ASCII art
///
/// This is the main entry point for the library. It takes raw image bytes
/// and a configuration, and returns the rendered output.
pub fn convert(image_data: &[u8], config: &AsciiConfig) -> Result<Vec<u8>> {
    // 1. Load and prepare image
    let img = AsciiImage::from_bytes(image_data)?;

    // 2. Calculate grid
    let grid = Grid::from_image(&img, config.cell_width, config.cell_height);

    // 3. Generate character shape vectors and build lookup
    let shape_table = ShapeTable::generate(config.font, config.cell_width, config.cell_height);
    let mut lookup = CachedLookup::new(&shape_table);

    // 4. Convert each cell to a character
    let mut ascii_rows: Vec<String> = Vec::with_capacity(grid.rows as usize);

    for row in 0..grid.rows {
        let mut row_chars = String::with_capacity(grid.cols as usize);

        for col in 0..grid.cols {
            // Sample internal circles
            let mut sampling_vec = sample_internal(&img, &grid, col, row);

            // Sample external circles for directional contrast
            let external_samples = sample_external(&img, &grid, col, row);

            // Apply contrast enhancement
            enhance_full(
                &mut sampling_vec,
                &external_samples,
                config.contrast_exponent,
                0.5, // directional strength
            );

            // Find nearest character
            let ch = lookup.find_nearest(&sampling_vec);
            row_chars.push(ch);
        }

        ascii_rows.push(row_chars);
    }

    // 5. Generate output based on format
    match config.output_format {
        OutputFormat::Text => {
            let output = ascii_rows.join("\n");
            Ok(output.into_bytes())
        }
        OutputFormat::Pdf | OutputFormat::Svg => {
            // TODO: Implement Typst output
            Err(Error::Other("PDF/SVG output not yet implemented".to_string()))
        }
    }
}

/// Convert an image to ASCII art and return as a string
///
/// Convenience function that returns the ASCII art as a String.
pub fn convert_to_string(image_data: &[u8], config: &AsciiConfig) -> Result<String> {
    let mut text_config = config.clone();
    text_config.output_format = OutputFormat::Text;

    let bytes = convert(image_data, &text_config)?;
    String::from_utf8(bytes).map_err(|e| Error::Other(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ::image::GrayImage;

    fn create_test_image(width: u32, height: u32, value: u8) -> Vec<u8> {
        let img = GrayImage::from_pixel(width, height, ::image::Luma([value]));
        let dynamic = ::image::DynamicImage::ImageLuma8(img);
        let mut bytes = Vec::new();
        dynamic
            .write_to(&mut std::io::Cursor::new(&mut bytes), ::image::ImageFormat::Png)
            .unwrap();
        bytes
    }

    #[test]
    fn test_convert_black_image() {
        let config = AsciiConfig::default();
        let image_data = create_test_image(80, 80, 0);

        let result = convert(&image_data, &config);
        assert!(result.is_ok());

        let output = String::from_utf8(result.unwrap()).unwrap();
        // Black image should produce mostly space or low-density characters
        assert!(!output.is_empty());
    }

    #[test]
    fn test_convert_white_image() {
        let config = AsciiConfig::default();
        let image_data = create_test_image(80, 80, 255);

        let result = convert(&image_data, &config);
        assert!(result.is_ok());

        let output = String::from_utf8(result.unwrap()).unwrap();
        assert!(!output.is_empty());
    }

    #[test]
    fn test_convert_to_string() {
        let config = AsciiConfig::default();
        let image_data = create_test_image(80, 80, 128);

        let result = convert_to_string(&image_data, &config);
        assert!(result.is_ok());
    }
}
