//! Typst-based rendering of ASCII art to PDF, SVG, and PNG

use typst::diag::FileError;
use typst::foundations::{Bytes, Datetime};
use typst::layout::PagedDocument;
use typst::syntax::{FileId, Source, VirtualPath};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};

use crate::config::OutputFormat;
use crate::error::{Error, Result};

/// The Typst template for rendering ASCII art, embedded at compile time
const TEMPLATE: &str = include_str!("../assets/ascii_art_template.typ");

/// The Inconsolata font data
const FONT_DATA: &[u8] = include_bytes!("../assets/Inconsolata-Regular.ttf");

/// Minimal World implementation for compiling our ASCII art template
struct AsciiWorld {
    source: Source,
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
}

impl AsciiWorld {
    fn new(ascii_content: &str) -> Self {
        // Inject ASCII content into template
        let typst_source = TEMPLATE.replace("placeholder", ascii_content);

        // Create source file
        let file_id = FileId::new(None, VirtualPath::new("main.typ"));
        let source = Source::new(file_id, typst_source);

        // Load fonts
        let font_data = Bytes::new(FONT_DATA.to_vec());
        let fonts: Vec<Font> = Font::iter(font_data).collect();

        // Build font book
        let mut book = FontBook::new();
        for font in &fonts {
            book.push(font.info().clone());
        }

        Self {
            source,
            library: LazyHash::new(Library::default()),
            book: LazyHash::new(book),
            fonts,
        }
    }
}

impl World for AsciiWorld {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &self.book
    }

    fn main(&self) -> FileId {
        self.source.id()
    }

    fn source(&self, id: FileId) -> std::result::Result<Source, FileError> {
        if id == self.source.id() {
            Ok(self.source.clone())
        } else {
            Err(FileError::NotFound(id.vpath().as_rooted_path().into()))
        }
    }

    fn file(&self, id: FileId) -> std::result::Result<Bytes, FileError> {
        Err(FileError::NotFound(id.vpath().as_rooted_path().into()))
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.get(index).cloned()
    }

    fn today(&self, _offset: Option<i64>) -> Option<Datetime> {
        Datetime::from_ymd(2025, 1, 1)
    }
}

/// Render ASCII art rows to the specified output format via Typst
pub fn render_typst(ascii_rows: &[String], format: OutputFormat) -> Result<Vec<u8>> {
    let ascii_content = ascii_rows.join("\n");

    let world = AsciiWorld::new(&ascii_content);

    // Compile the document
    let document = typst::compile::<PagedDocument>(&world)
        .output
        .map_err(|errors| {
            let msg = errors
                .iter()
                .map(|e| e.message.to_string())
                .collect::<Vec<_>>()
                .join("; ");
            Error::TypstRender(format!("Compilation failed: {}", msg))
        })?;

    match format {
        OutputFormat::Png => render_png(&document),
        OutputFormat::Pdf => render_pdf(&document),
        OutputFormat::Svg => render_svg(&document),
        OutputFormat::Text => unreachable!("Text format should not reach Typst rendering"),
    }
}

fn render_png(document: &PagedDocument) -> Result<Vec<u8>> {
    let page = document
        .pages
        .first()
        .ok_or_else(|| Error::TypstRender("No pages in document".to_string()))?;

    let pixmap = typst_render::render(page, 2.0);

    pixmap
        .encode_png()
        .map_err(|e| Error::TypstRender(format!("PNG encoding failed: {}", e)))
}

fn render_pdf(document: &PagedDocument) -> Result<Vec<u8>> {
    let options = typst_pdf::PdfOptions::default();
    typst_pdf::pdf(document, &options).map_err(|errors| {
        let msg = errors
            .iter()
            .map(|e| e.message.to_string())
            .collect::<Vec<_>>()
            .join("; ");
        Error::TypstRender(format!("PDF generation failed: {}", msg))
    })
}

fn render_svg(document: &PagedDocument) -> Result<Vec<u8>> {
    let page = document
        .pages
        .first()
        .ok_or_else(|| Error::TypstRender("No pages in document".to_string()))?;

    let svg_string = typst_svg::svg(page);
    Ok(svg_string.into_bytes())
}
