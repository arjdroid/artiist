//! Image loading and grid calculation
//!
//! This module handles loading images and calculating the grid dimensions
//! for ASCII art conversion.

use crate::error::Result;
use image::{DynamicImage, GrayImage, ImageReader};
use std::io::Cursor;

/// A loaded grayscale image ready for ASCII conversion
#[derive(Debug, Clone)]
pub struct AsciiImage {
    /// The grayscale image data
    pub gray: GrayImage,
    /// Original width in pixels
    pub width: u32,
    /// Original height in pixels
    pub height: u32,
}

impl AsciiImage {
    /// Load an image from raw bytes and convert to grayscale
    pub fn from_bytes(data: &[u8]) -> Result<Self> {
        let img = ImageReader::new(Cursor::new(data))
            .with_guessed_format()?
            .decode()?;

        Ok(Self::from_dynamic(img))
    }

    /// Convert a DynamicImage to our internal format
    pub fn from_dynamic(img: DynamicImage) -> Self {
        let width = img.width();
        let height = img.height();
        let gray = img.into_luma8();

        Self {
            gray,
            width,
            height,
        }
    }

    /// Get the grayscale value at a pixel position (0.0 = black, 1.0 = white)
    pub fn get_value(&self, x: u32, y: u32) -> f32 {
        if x >= self.width || y >= self.height {
            return 0.0;
        }
        let pixel = self.gray.get_pixel(x, y);
        pixel.0[0] as f32 / 255.0
    }

    /// Get the grayscale value at a floating point position using bilinear interpolation
    pub fn sample(&self, x: f32, y: f32) -> f32 {
        // Clamp to image bounds
        let x = x.clamp(0.0, (self.width - 1) as f32);
        let y = y.clamp(0.0, (self.height - 1) as f32);

        let x0 = x.floor() as u32;
        let y0 = y.floor() as u32;
        let x1 = (x0 + 1).min(self.width - 1);
        let y1 = (y0 + 1).min(self.height - 1);

        let fx = x - x0 as f32;
        let fy = y - y0 as f32;

        // Bilinear interpolation
        let v00 = self.get_value(x0, y0);
        let v10 = self.get_value(x1, y0);
        let v01 = self.get_value(x0, y1);
        let v11 = self.get_value(x1, y1);

        let v0 = v00 * (1.0 - fx) + v10 * fx;
        let v1 = v01 * (1.0 - fx) + v11 * fx;

        v0 * (1.0 - fy) + v1 * fy
    }
}

/// Grid parameters for ASCII conversion
#[derive(Debug, Clone)]
pub struct Grid {
    /// Number of columns (characters per row)
    pub cols: u32,
    /// Number of rows (lines of text)
    pub rows: u32,
    /// Width of each cell in pixels
    pub cell_width: u32,
    /// Height of each cell in pixels
    pub cell_height: u32,
    /// Total width covered by the grid in pixels
    pub total_width: u32,
    /// Total height covered by the grid in pixels
    pub total_height: u32,
    /// X offset to center the grid on the image
    pub offset_x: u32,
    /// Y offset to center the grid on the image
    pub offset_y: u32,
}

impl Grid {
    /// Calculate grid dimensions for an image
    pub fn from_image(image: &AsciiImage, cell_width: u32, cell_height: u32) -> Self {
        let cols = image.width / cell_width;
        let rows = image.height / cell_height;

        let total_width = cols * cell_width;
        let total_height = rows * cell_height;

        // Center the grid on the image
        let offset_x = (image.width - total_width) / 2;
        let offset_y = (image.height - total_height) / 2;

        Self {
            cols,
            rows,
            cell_width,
            cell_height,
            total_width,
            total_height,
            offset_x,
            offset_y,
        }
    }

    /// Get the top-left pixel position of a cell
    pub fn cell_origin(&self, col: u32, row: u32) -> (u32, u32) {
        let x = self.offset_x + col * self.cell_width;
        let y = self.offset_y + row * self.cell_height;
        (x, y)
    }

    /// Get the center pixel position of a cell
    pub fn cell_center(&self, col: u32, row: u32) -> (f32, f32) {
        let (x, y) = self.cell_origin(col, row);
        let cx = x as f32 + self.cell_width as f32 / 2.0;
        let cy = y as f32 + self.cell_height as f32 / 2.0;
        (cx, cy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_grid_calculation() {
        // Create a simple test image
        let gray = GrayImage::new(160, 100);
        let image = AsciiImage {
            gray,
            width: 160,
            height: 100,
        };

        let grid = Grid::from_image(&image, 8, 16);

        assert_eq!(grid.cols, 20); // 160 / 8
        assert_eq!(grid.rows, 6); // 100 / 16 = 6 (integer division)
        assert_eq!(grid.cell_width, 8);
        assert_eq!(grid.cell_height, 16);
    }

    #[test]
    fn test_cell_origin() {
        let gray = GrayImage::new(80, 32);
        let image = AsciiImage {
            gray,
            width: 80,
            height: 32,
        };

        let grid = Grid::from_image(&image, 8, 16);

        assert_eq!(grid.cell_origin(0, 0), (0, 0));
        assert_eq!(grid.cell_origin(1, 0), (8, 0));
        assert_eq!(grid.cell_origin(0, 1), (0, 16));
        assert_eq!(grid.cell_origin(5, 1), (40, 16));
    }

    #[test]
    fn test_bilinear_sampling() {
        // Create a 2x2 test image with known values
        let mut gray = GrayImage::new(2, 2);
        gray.put_pixel(0, 0, image::Luma([0])); // top-left: black
        gray.put_pixel(1, 0, image::Luma([255])); // top-right: white
        gray.put_pixel(0, 1, image::Luma([255])); // bottom-left: white
        gray.put_pixel(1, 1, image::Luma([0])); // bottom-right: black

        let image = AsciiImage {
            gray,
            width: 2,
            height: 2,
        };

        // Center should be average of all four corners
        let center = image.sample(0.5, 0.5);
        assert!((center - 0.5).abs() < 0.01);

        // Corners should match exact pixel values
        assert!((image.sample(0.0, 0.0) - 0.0).abs() < 0.01);
        assert!((image.sample(1.0, 0.0) - 1.0).abs() < 0.01);
    }
}
