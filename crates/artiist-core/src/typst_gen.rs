//! Typst document generation and compilation
//!
//! This module generates Typst markup from ASCII grids and compiles
//! the result to PDF or SVG using raw code blocks.

use crate::config::{Font, OutputFormat};
use crate::error::{Error, Result};

/// An ASCII grid ready for rendering
#[derive(Debug, Clone)]
pub struct AsciiGrid {
    /// Characters arranged in rows
    pub rows: Vec<Vec<char>>,
    /// Number of columns
    pub cols: usize,
    /// Number of rows
    pub num_rows: usize,
}

impl AsciiGrid {
    /// Create a new empty grid
    pub fn new(cols: usize, rows: usize) -> Self {
        Self {
            rows: vec![vec![' '; cols]; rows],
            cols,
            num_rows: rows,
        }
    }

    /// Set a character at a position
    pub fn set(&mut self, col: usize, row: usize, ch: char) {
        if row < self.num_rows && col < self.cols {
            self.rows[row][col] = ch;
        }
    }

    /// Get a character at a position
    pub fn get(&self, col: usize, row: usize) -> char {
        if row < self.num_rows && col < self.cols {
            self.rows[row][col]
        } else {
            ' '
        }
    }
}

/// Get the Typst font name for a font variant
fn typst_font_name(font: Font) -> &'static str {
    match font {
        Font::Inconsolata => "Inconsolata",
        Font::NotoSansMono => "Noto Sans Mono",
        Font::RobotoMono => "Roboto Mono",
    }
}

/// Generate Typst source code from an ASCII grid
///
/// Uses raw code blocks (```) for the content since backticks are
/// excluded from the ASCII character set, no escaping is needed.
pub fn generate_typst_source(
    grid: &AsciiGrid,
    font: Font,
    page_width: Option<u32>,
    page_height: Option<u32>,
) -> String {
    let font_name = typst_font_name(font);

    // Calculate appropriate font size based on grid and page dimensions
    let (width, height, font_size) = if let (Some(w), Some(h)) = (page_width, page_height) {
        // Auto-calculate font size to fit
        let char_width_ratio = w as f32 / grid.cols as f32;
        let char_height_ratio = h as f32 / grid.num_rows as f32;
        let size = (char_width_ratio.min(char_height_ratio) * 0.9) as u32;
        (format!("{}pt", w), format!("{}pt", h), size.max(4))
    } else {
        // Auto size
        ("auto".to_string(), "auto".to_string(), 8)
    };

    let mut source = String::new();

    // Page setup
    source.push_str(&format!(
        r#"#set page(
  width: {},
  height: {},
  margin: 4pt,
)

#set text(
  font: "{}",
  size: {}pt,
)

#set par(leading: 0pt)

```
"#,
        width, height, font_name, font_size
    ));

    // Grid content (in raw block, no escaping needed for most chars)
    for row in &grid.rows {
        for &ch in row {
            source.push(ch);
        }
        source.push('\n');
    }

    source.push_str("```\n");

    source
}

/// Compile Typst source to output bytes
pub fn compile_typst(source: &str, format: OutputFormat) -> Result<Vec<u8>> {
    // Create a minimal world for compilation
    let world = MinimalWorld::new(source);

    // Compile
    let document = typst::compile(&world).output.map_err(|errors| {
        let error_msgs: Vec<String> = errors
            .into_iter()
            .map(|e| e.message.to_string())
            .collect();
        Error::TypstRender(error_msgs.join("; "))
    })?;

    // Export based on format
    match format {
        OutputFormat::Pdf => {
            let options = typst_pdf::PdfOptions::default();
            let pdf_bytes = typst_pdf::pdf(&document, &options)
                .map_err(|e| Error::TypstRender(format!("PDF export error: {:?}", e)))?;
            Ok(pdf_bytes)
        }
        OutputFormat::Svg => {
            // Export first page as SVG
            if let Some(page) = document.pages.first() {
                let svg = typst_svg::svg(page);
                Ok(svg.into_bytes())
            } else {
                Err(Error::TypstRender("No pages in document".to_string()))
            }
        }
    }
}

/// Minimal Typst world implementation for standalone compilation
struct MinimalWorld {
    source: typst::syntax::Source,
    library: typst::Library,
    fonts: Vec<typst::text::Font>,
    now: time::OffsetDateTime,
}

impl MinimalWorld {
    fn new(source_text: &str) -> Self {
        // Create source
        let source = typst::syntax::Source::detached(source_text);

        // Load standard library
        let library = typst::Library::default();

        // Load fonts from typst-assets
        let fonts = typst_assets::fonts()
            .flat_map(|data| typst::text::Font::iter(data.into()))
            .collect();

        Self {
            source,
            library,
            fonts,
            now: time::OffsetDateTime::now_utc(),
        }
    }
}

impl typst::World for MinimalWorld {
    fn library(&self) -> &typst::Library {
        &self.library
    }

    fn book(&self) -> &typst::text::FontBook {
        // Build font book from loaded fonts
        static BOOK: std::sync::OnceLock<typst::text::FontBook> = std::sync::OnceLock::new();
        BOOK.get_or_init(|| {
            let mut book = typst::text::FontBook::new();
            for font in &self.fonts {
                book.push(font.info().clone());
            }
            book
        })
    }

    fn main(&self) -> typst::syntax::FileId {
        self.source.id()
    }

    fn source(&self, id: typst::syntax::FileId) -> typst::diag::FileResult<typst::syntax::Source> {
        if id == self.source.id() {
            Ok(self.source.clone())
        } else {
            Err(typst::diag::FileError::NotFound(
                id.vpath().as_rootless_path().into(),
            ))
        }
    }

    fn file(&self, _id: typst::syntax::FileId) -> typst::diag::FileResult<typst::foundations::Bytes> {
        Err(typst::diag::FileError::NotFound(std::path::PathBuf::new()))
    }

    fn font(&self, index: usize) -> Option<typst::text::Font> {
        self.fonts.get(index).cloned()
    }

    fn today(&self, _offset: Option<i64>) -> Option<typst::foundations::Datetime> {
        Some(typst::foundations::Datetime::Date(
            typst::foundations::datetime::Date::from_ymd(
                self.now.year(),
                self.now.month() as u8,
                self.now.day(),
            )?,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_grid_creation() {
        let grid = AsciiGrid::new(10, 5);
        assert_eq!(grid.cols, 10);
        assert_eq!(grid.num_rows, 5);
    }

    #[test]
    fn test_grid_set_get() {
        let mut grid = AsciiGrid::new(10, 5);
        grid.set(3, 2, 'X');
        assert_eq!(grid.get(3, 2), 'X');
        assert_eq!(grid.get(0, 0), ' '); // Default is space
    }

    #[test]
    fn test_generate_typst_source() {
        let mut grid = AsciiGrid::new(3, 2);
        grid.set(0, 0, 'A');
        grid.set(1, 0, 'B');
        grid.set(2, 0, 'C');
        grid.set(0, 1, 'X');
        grid.set(1, 1, 'Y');
        grid.set(2, 1, 'Z');

        let source = generate_typst_source(&grid, Font::Inconsolata, None, None);

        assert!(source.contains("Inconsolata"));
        assert!(source.contains("ABC"));
        assert!(source.contains("XYZ"));
    }

    #[test]
    fn test_typst_font_names() {
        assert_eq!(typst_font_name(Font::Inconsolata), "Inconsolata");
        assert_eq!(typst_font_name(Font::NotoSansMono), "Noto Sans Mono");
        assert_eq!(typst_font_name(Font::RobotoMono), "Roboto Mono");
    }
}
