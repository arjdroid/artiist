//! Sampling circle geometry and image sampling
//!
//! This module defines the 6 internal sampling circles used for shape vector matching,
//! and the 10 external sampling circles used for directional contrast enhancement.

use crate::image::{AsciiImage, Grid};

/// Number of internal sampling circles (6D shape vector)
pub const NUM_INTERNAL_CIRCLES: usize = 6;

/// Number of external sampling circles for directional contrast
pub const NUM_EXTERNAL_CIRCLES: usize = 10;

/// A sampling circle defined relative to a character cell
#[derive(Debug, Clone, Copy)]
pub struct SamplingCircle {
    /// X position relative to cell (0.0 = left edge, 1.0 = right edge)
    pub x: f32,
    /// Y position relative to cell (0.0 = top edge, 1.0 = bottom edge)
    pub y: f32,
    /// Radius relative to cell width
    pub radius: f32,
}

impl SamplingCircle {
    pub const fn new(x: f32, y: f32, radius: f32) -> Self {
        Self { x, y, radius }
    }
}

/// The 6 internal sampling circles in a staggered 2x3 layout
///
/// Layout within a character cell:
/// ```text
/// ┌─────────────┐
/// │  ○     ○    │  [0] top-left, [1] top-right
/// │    ○     ○  │  [2] middle-left, [3] middle-right (staggered)
/// │  ○     ○    │  [4] bottom-left, [5] bottom-right
/// └─────────────┘
/// ```
///
/// The circles are slightly staggered to provide better coverage.
pub const INTERNAL_CIRCLES: [SamplingCircle; NUM_INTERNAL_CIRCLES] = [
    // Top row - left lowered, right raised for staggering
    SamplingCircle::new(0.25, 0.17 + 0.04, 0.20),  // [0] top-left (lowered)
    SamplingCircle::new(0.75, 0.17 - 0.04, 0.20),  // [1] top-right (raised)
    // Middle row - left lowered, right raised
    SamplingCircle::new(0.25, 0.50 + 0.04, 0.20),  // [2] middle-left (lowered)
    SamplingCircle::new(0.75, 0.50 - 0.04, 0.20),  // [3] middle-right (raised)
    // Bottom row - left lowered, right raised
    SamplingCircle::new(0.25, 0.83 + 0.04, 0.20),  // [4] bottom-left (lowered)
    SamplingCircle::new(0.75, 0.83 - 0.04, 0.20),  // [5] bottom-right (raised)
];

/// The 10 external sampling circles for directional contrast enhancement
///
/// These circles reach into neighboring cells and are used to detect
/// brightness discontinuities at cell boundaries.
///
/// Layout around the cell:
/// ```text
///       [0] [1] [2] [3]     (top edge)
///     [4]             [5]   (left/right upper)
///     [6]             [7]   (left/right lower)
///       [8] [9] [10][11]    (bottom edge - but we use 10 total)
/// ```
///
/// Actually using 10 circles: 4 top, 2 left, 2 right, 2 bottom (corners shared)
pub const EXTERNAL_CIRCLES: [SamplingCircle; NUM_EXTERNAL_CIRCLES] = [
    // Top edge (y = -0.17, reaching into cell above)
    SamplingCircle::new(0.125, -0.17, 0.15), // [0] top-left-left
    SamplingCircle::new(0.375, -0.17, 0.15), // [1] top-left-right
    SamplingCircle::new(0.625, -0.17, 0.15), // [2] top-right-left
    SamplingCircle::new(0.875, -0.17, 0.15), // [3] top-right-right
    // Left edge (x = -0.17)
    SamplingCircle::new(-0.17, 0.33, 0.15),  // [4] left-upper
    SamplingCircle::new(-0.17, 0.67, 0.15),  // [5] left-lower
    // Right edge (x = 1.17)
    SamplingCircle::new(1.17, 0.33, 0.15),   // [6] right-upper
    SamplingCircle::new(1.17, 0.67, 0.15),   // [7] right-lower
    // Bottom edge (y = 1.17)
    SamplingCircle::new(0.25, 1.17, 0.15),   // [8] bottom-left
    SamplingCircle::new(0.75, 1.17, 0.15),   // [9] bottom-right
];

/// Mapping from internal circles to their influencing external circles
///
/// Each internal circle is influenced by a subset of external circles
/// based on spatial proximity. When an external circle samples a
/// significantly lighter area, it pushes down the corresponding
/// internal component (directional contrast enhancement).
pub const EXTERNAL_INFLUENCE: [[usize; 4]; NUM_INTERNAL_CIRCLES] = [
    [0, 1, 4, 4],  // Internal[0] (top-left) ← top-left externals + left side
    [2, 3, 6, 6],  // Internal[1] (top-right) ← top-right externals + right side
    [4, 4, 5, 5],  // Internal[2] (middle-left) ← left side externals
    [6, 6, 7, 7],  // Internal[3] (middle-right) ← right side externals
    [5, 5, 8, 8],  // Internal[4] (bottom-left) ← left lower + bottom-left
    [7, 7, 9, 9],  // Internal[5] (bottom-right) ← right lower + bottom-right
];

/// A 6-dimensional sampling vector
pub type SamplingVector = [f32; NUM_INTERNAL_CIRCLES];

/// External sampling values (10 dimensions)
pub type ExternalSamples = [f32; NUM_EXTERNAL_CIRCLES];

/// Sample a single circle from an image
///
/// Uses supersampling with multiple points within the circle for accuracy.
fn sample_circle(
    image: &AsciiImage,
    grid: &Grid,
    col: u32,
    row: u32,
    circle: &SamplingCircle,
) -> f32 {
    let (origin_x, origin_y) = grid.cell_origin(col, row);
    let cell_w = grid.cell_width as f32;
    let cell_h = grid.cell_height as f32;

    // Calculate absolute circle center
    let cx = origin_x as f32 + circle.x * cell_w;
    let cy = origin_y as f32 + circle.y * cell_h;

    // Use the smaller dimension for radius to keep circles round
    let radius = circle.radius * cell_w.min(cell_h);

    // Supersample: use a grid of points within the circle
    const SAMPLES_PER_AXIS: i32 = 5;
    let mut sum = 0.0;
    let mut count = 0;

    for dy in -SAMPLES_PER_AXIS..=SAMPLES_PER_AXIS {
        for dx in -SAMPLES_PER_AXIS..=SAMPLES_PER_AXIS {
            let px = cx + (dx as f32 / SAMPLES_PER_AXIS as f32) * radius;
            let py = cy + (dy as f32 / SAMPLES_PER_AXIS as f32) * radius;

            // Check if point is within circle
            let dist_sq = (px - cx).powi(2) + (py - cy).powi(2);
            if dist_sq <= radius * radius {
                sum += image.sample(px, py);
                count += 1;
            }
        }
    }

    if count > 0 {
        sum / count as f32
    } else {
        0.0
    }
}

/// Sample the 6 internal circles for a grid cell
pub fn sample_internal(
    image: &AsciiImage,
    grid: &Grid,
    col: u32,
    row: u32,
) -> SamplingVector {
    let mut result = [0.0; NUM_INTERNAL_CIRCLES];
    for (i, circle) in INTERNAL_CIRCLES.iter().enumerate() {
        result[i] = sample_circle(image, grid, col, row, circle);
    }
    result
}

/// Sample the 10 external circles for a grid cell
///
/// External circles may reach into neighboring cells, so this handles
/// boundary conditions by clamping to image bounds.
pub fn sample_external(
    image: &AsciiImage,
    grid: &Grid,
    col: u32,
    row: u32,
) -> ExternalSamples {
    let mut result = [0.0; NUM_EXTERNAL_CIRCLES];
    for (i, circle) in EXTERNAL_CIRCLES.iter().enumerate() {
        result[i] = sample_circle(image, grid, col, row, circle);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::GrayImage;

    fn make_test_image(width: u32, height: u32, value: u8) -> AsciiImage {
        let gray = GrayImage::from_pixel(width, height, image::Luma([value]));
        AsciiImage {
            gray,
            width,
            height,
        }
    }

    #[test]
    fn test_internal_circle_count() {
        assert_eq!(INTERNAL_CIRCLES.len(), NUM_INTERNAL_CIRCLES);
        assert_eq!(NUM_INTERNAL_CIRCLES, 6);
    }

    #[test]
    fn test_external_circle_count() {
        assert_eq!(EXTERNAL_CIRCLES.len(), NUM_EXTERNAL_CIRCLES);
        assert_eq!(NUM_EXTERNAL_CIRCLES, 10);
    }

    #[test]
    fn test_internal_circles_within_cell() {
        // All internal circles should be within the cell bounds [0, 1]
        for circle in &INTERNAL_CIRCLES {
            assert!(circle.x >= 0.0 && circle.x <= 1.0, "x out of bounds: {}", circle.x);
            assert!(circle.y >= 0.0 && circle.y <= 1.0, "y out of bounds: {}", circle.y);
        }
    }

    #[test]
    fn test_sample_uniform_image() {
        // A uniform gray image should produce uniform sampling vectors
        let image = make_test_image(80, 160, 128);
        let grid = Grid::from_image(&image, 8, 16);

        let samples = sample_internal(&image, &grid, 5, 5);

        // All samples should be approximately 0.5 (128/255)
        for s in &samples {
            assert!((*s - 0.5).abs() < 0.1, "Sample {} too far from 0.5", s);
        }
    }

    #[test]
    fn test_sample_black_image() {
        let image = make_test_image(80, 160, 0);
        let grid = Grid::from_image(&image, 8, 16);

        let samples = sample_internal(&image, &grid, 0, 0);

        for s in &samples {
            assert!(*s < 0.01, "Black image should produce near-zero samples");
        }
    }

    #[test]
    fn test_sample_white_image() {
        let image = make_test_image(80, 160, 255);
        let grid = Grid::from_image(&image, 8, 16);

        let samples = sample_internal(&image, &grid, 0, 0);

        for s in &samples {
            assert!(*s > 0.99, "White image should produce near-one samples");
        }
    }

    #[test]
    fn test_external_influence_valid_indices() {
        // All indices in EXTERNAL_INFLUENCE should be valid
        for influences in &EXTERNAL_INFLUENCE {
            for &idx in influences {
                assert!(idx < NUM_EXTERNAL_CIRCLES, "Invalid external circle index: {}", idx);
            }
        }
    }
}
