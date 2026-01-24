//! Character shape vector generation
//!
//! This module generates 6D shape vectors for ASCII characters by rendering
//! them to bitmaps and measuring overlap with the sampling circles.

use crate::config::Font;
use crate::sampling::{SamplingCircle, INTERNAL_CIRCLES, NUM_INTERNAL_CIRCLES};
use ab_glyph::{Font as AbGlyphFont, FontRef, PxScale, ScaleFont};

/// A 6D shape vector representing character shape
pub type ShapeVector = [f32; NUM_INTERNAL_CIRCLES];

/// The restricted ASCII character set for shape matching
///
/// Excludes backticks (`) and other problematic characters for Typst.
pub const ASCII_CHARS: &[char] = &[
    ' ', '!', '"', '#', '$', '%', '&', '\'', '(', ')', '*', '+', ',', '-', '.', '/',
    '0', '1', '2', '3', '4', '5', '6', '7', '8', '9',
    ':', ';', '<', '=', '>', '?', '@',
    'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J', 'K', 'L', 'M',
    'N', 'O', 'P', 'Q', 'R', 'S', 'T', 'U', 'V', 'W', 'X', 'Y', 'Z',
    '[', '\\', ']', '^', '_',
    'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l', 'm',
    'n', 'o', 'p', 'q', 'r', 's', 't', 'u', 'v', 'w', 'x', 'y', 'z',
    '{', '|', '}', '~',
];

/// Pre-computed shape vectors for all ASCII characters
#[derive(Debug, Clone)]
pub struct ShapeTable {
    /// Shape vectors indexed by character position in ASCII_CHARS
    pub vectors: Vec<ShapeVector>,
    /// The characters in the same order as vectors
    pub chars: Vec<char>,
}

impl ShapeTable {
    /// Generate shape vectors for a font
    pub fn generate(font: Font, cell_width: u32, cell_height: u32) -> Self {
        let font_data = get_font_data(font);
        let font_ref = FontRef::try_from_slice(font_data)
            .expect("Failed to load embedded font");

        // Scale font to fit cell
        let scale = PxScale::from(cell_height as f32);
        let scaled_font = font_ref.as_scaled(scale);

        let mut vectors = Vec::with_capacity(ASCII_CHARS.len());
        let chars: Vec<char> = ASCII_CHARS.to_vec();

        for &ch in ASCII_CHARS {
            let vector = compute_char_shape(&scaled_font, ch, cell_width, cell_height);
            vectors.push(vector);
        }

        // Normalize vectors so each dimension spans [0, 1]
        normalize_vectors(&mut vectors);

        Self { vectors, chars }
    }

    /// Find the index of a character in the table
    pub fn char_index(&self, ch: char) -> Option<usize> {
        self.chars.iter().position(|&c| c == ch)
    }

    /// Get the shape vector for a character
    pub fn get_vector(&self, ch: char) -> Option<&ShapeVector> {
        self.char_index(ch).map(|i| &self.vectors[i])
    }
}

/// Get embedded font data for a font variant
fn get_font_data(font: Font) -> &'static [u8] {
    match font {
        // For now, use the same embedded font for all variants
        // In production, you'd embed multiple font files
        Font::Inconsolata | Font::NotoSansMono | Font::RobotoMono => {
            // Using a simple fallback - in real implementation, embed actual fonts
            include_bytes!("../assets/Inconsolata-Regular.ttf")
        }
    }
}

/// Compute the shape vector for a single character
fn compute_char_shape<F: ab_glyph::Font>(
    font: &ab_glyph::PxScaleFont<&F>,
    ch: char,
    cell_width: u32,
    cell_height: u32,
) -> ShapeVector {
    let mut result = [0.0; NUM_INTERNAL_CIRCLES];

    // Get the glyph for this character
    let glyph_id = font.glyph_id(ch);
    let glyph = glyph_id.with_scale_and_position(font.scale(), ab_glyph::point(0.0, 0.0));

    // Get outline if available
    let outline = match font.outline_glyph(glyph) {
        Some(o) => o,
        None => {
            // No outline (e.g., space character) - return zeros
            return result;
        }
    };

    let bounds = outline.px_bounds();

    // Create a bitmap for the character
    let bitmap_width = cell_width as usize;
    let bitmap_height = cell_height as usize;
    let mut bitmap = vec![0.0f32; bitmap_width * bitmap_height];

    // Calculate offset to center the glyph in the cell
    let glyph_width = bounds.width();
    let glyph_height = bounds.height();
    let offset_x = (cell_width as f32 - glyph_width) / 2.0 - bounds.min.x;
    let offset_y = (cell_height as f32 - glyph_height) / 2.0 - bounds.min.y;

    // Rasterize the glyph
    outline.draw(|x, y, coverage| {
        let px = (x as f32 + offset_x) as i32;
        let py = (y as f32 + offset_y) as i32;

        if px >= 0 && px < bitmap_width as i32 && py >= 0 && py < bitmap_height as i32 {
            let idx = py as usize * bitmap_width + px as usize;
            bitmap[idx] = coverage;
        }
    });

    // Sample each internal circle
    for (i, circle) in INTERNAL_CIRCLES.iter().enumerate() {
        result[i] = sample_circle_from_bitmap(
            &bitmap,
            bitmap_width,
            bitmap_height,
            circle,
        );
    }

    result
}

/// Sample a circle from a character bitmap
fn sample_circle_from_bitmap(
    bitmap: &[f32],
    width: usize,
    height: usize,
    circle: &SamplingCircle,
) -> f32 {
    let cx = circle.x * width as f32;
    let cy = circle.y * height as f32;
    let radius = circle.radius * width.min(height) as f32;

    let mut sum = 0.0;
    let mut count = 0;

    // Sample points within the circle
    let r_int = radius.ceil() as i32;
    for dy in -r_int..=r_int {
        for dx in -r_int..=r_int {
            let px = cx + dx as f32;
            let py = cy + dy as f32;

            // Check if within circle
            let dist_sq = (dx as f32).powi(2) + (dy as f32).powi(2);
            if dist_sq > radius * radius {
                continue;
            }

            // Check bounds
            let ix = px as i32;
            let iy = py as i32;
            if ix >= 0 && ix < width as i32 && iy >= 0 && iy < height as i32 {
                let idx = iy as usize * width + ix as usize;
                sum += bitmap[idx];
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

/// Normalize vectors so each dimension spans [0, 1]
fn normalize_vectors(vectors: &mut [ShapeVector]) {
    if vectors.is_empty() {
        return;
    }

    for dim in 0..NUM_INTERNAL_CIRCLES {
        let min = vectors.iter().map(|v| v[dim]).fold(f32::INFINITY, f32::min);
        let max = vectors.iter().map(|v| v[dim]).fold(f32::NEG_INFINITY, f32::max);

        let range = max - min;
        if range > 0.0 {
            for v in vectors.iter_mut() {
                v[dim] = (v[dim] - min) / range;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ascii_chars_count() {
        // Should have ~92 characters (printable ASCII minus backtick and some others)
        assert!(ASCII_CHARS.len() >= 90);
        assert!(ASCII_CHARS.len() <= 95);
    }

    #[test]
    fn test_no_backtick() {
        // Backticks should be excluded
        assert!(!ASCII_CHARS.contains(&'`'));
    }

    #[test]
    fn test_has_common_chars() {
        assert!(ASCII_CHARS.contains(&' '));
        assert!(ASCII_CHARS.contains(&'A'));
        assert!(ASCII_CHARS.contains(&'a'));
        assert!(ASCII_CHARS.contains(&'0'));
        assert!(ASCII_CHARS.contains(&'@'));
    }

    #[test]
    fn test_shape_table_generation() {
        let table = ShapeTable::generate(Font::Inconsolata, 8, 16);

        assert_eq!(table.vectors.len(), ASCII_CHARS.len());
        assert_eq!(table.chars.len(), ASCII_CHARS.len());
    }

    #[test]
    fn test_shape_vector_normalized() {
        let table = ShapeTable::generate(Font::Inconsolata, 8, 16);

        // After normalization, values should be in [0, 1]
        for v in &table.vectors {
            for &component in v {
                assert!(component >= 0.0 && component <= 1.0,
                    "Component {} out of range", component);
            }
        }
    }

    #[test]
    fn test_space_has_low_values() {
        let table = ShapeTable::generate(Font::Inconsolata, 8, 16);

        if let Some(space_vec) = table.get_vector(' ') {
            // Space should have low values (after normalization, might be 0)
            let sum: f32 = space_vec.iter().sum();
            assert!(sum < 3.0, "Space character has unexpectedly high shape values");
        }
    }

    #[test]
    fn test_at_sign_has_high_values() {
        let table = ShapeTable::generate(Font::Inconsolata, 8, 16);

        if let Some(at_vec) = table.get_vector('@') {
            // @ is a dense character, should have higher values than space
            let sum: f32 = at_vec.iter().sum();
            assert!(sum > 0.5, "@ character has unexpectedly low shape values (sum={})", sum);
        }
    }
}
