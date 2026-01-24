//! Artiist CLI - Command-line interface for ASCII art generation

use anyhow::Result;
use artiist_core::{AsciiConfig, convert};
use clap::Parser;
use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(name = "artiist")]
#[command(author, version, about, long_about = None)]
#[command(about = "Convert images to high-quality ASCII art")]
struct Args {
    /// Input image file
    #[arg(value_name = "INPUT")]
    input: PathBuf,

    /// Output file (optional - prints to stdout if not specified)
    #[arg(short, long, value_name = "OUTPUT")]
    output: Option<PathBuf>,

    /// Font to use (inconsolata, noto-sans-mono, roboto-mono)
    #[arg(long, default_value = "inconsolata")]
    font: String,

    /// Global contrast enhancement exponent (1.0-5.0)
    #[arg(long, default_value = "2.0")]
    contrast: f32,

    /// Directional contrast exponent (1.0-5.0)
    #[arg(long, default_value = "2.0")]
    directional_contrast: f32,

    /// Brightness threshold below which cells become spaces (0.0-1.0)
    #[arg(long, default_value = "0.05")]
    brightness_threshold: f32,

    /// Output format (text, pdf, svg, or png)
    #[arg(long, default_value = "text")]
    format: String,

    /// Width of each character cell in pixels
    #[arg(long, default_value = "8")]
    cell_width: u32,

    /// Height of each character cell in pixels
    #[arg(long, default_value = "16")]
    cell_height: u32,
}

fn main() -> Result<()> {
    let args = Args::parse();

    // Read input image
    let image_data = fs::read(&args.input)?;
    eprintln!("Loaded image: {}", args.input.display());

    // Parse configuration from arguments
    let mut config = AsciiConfig::default();
    config.contrast_exponent = args.contrast;
    config.directional_exponent = args.directional_contrast;
    config.brightness_threshold = args.brightness_threshold;
    config.cell_width = args.cell_width;
    config.cell_height = args.cell_height;

    // Parse font
    config.font = match args.font.as_str() {
        "inconsolata" => artiist_core::config::Font::Inconsolata,
        "noto-sans-mono" => artiist_core::config::Font::NotoSansMono,
        "roboto-mono" => artiist_core::config::Font::RobotoMono,
        _ => {
            eprintln!("Unknown font '{}', using default (Inconsolata)", args.font);
            artiist_core::config::Font::Inconsolata
        }
    };

    // Determine output format: explicit --format takes priority, then infer from extension
    let format_str = if args.format == "text" {
        if let Some(ref path) = args.output {
            match path.extension().and_then(|e| e.to_str()) {
                Some("png") => "png",
                Some("pdf") => "pdf",
                Some("svg") => "svg",
                _ => "text",
            }
        } else {
            "text"
        }
    } else {
        args.format.as_str()
    };

    config.output_format = match format_str {
        "text" | "txt" => artiist_core::config::OutputFormat::Text,
        "pdf" => artiist_core::config::OutputFormat::Pdf,
        "svg" => artiist_core::config::OutputFormat::Svg,
        "png" => artiist_core::config::OutputFormat::Png,
        _ => {
            eprintln!("Unknown format '{}', using default (text)", args.format);
            artiist_core::config::OutputFormat::Text
        }
    };

    eprintln!("Converting with config: {:?}", config);

    // Convert image to ASCII
    let output_data = convert(&image_data, &config)?;

    // Write output
    match args.output {
        Some(path) => {
            fs::write(&path, &output_data)?;
            eprintln!("Saved output to: {}", path.display());
        }
        None => {
            // Print to stdout
            io::stdout().write_all(&output_data)?;
            println!(); // Add newline at end
        }
    }

    Ok(())
}
