//! Artiist CLI - Command-line interface for ASCII art generation

use anyhow::Result;
use artiist_core::{AsciiConfig, convert};
use clap::Parser;
use std::fs;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(name = "artiist")]
#[command(author, version, about, long_about = None)]
#[command(about = "Convert images to high-quality ASCII art")]
struct Args {
    /// Input image file
    #[arg(value_name = "INPUT")]
    input: PathBuf,

    /// Output file (PDF or SVG)
    #[arg(short, long, value_name = "OUTPUT")]
    output: PathBuf,

    /// Font to use (inconsolata, noto-sans-mono, roboto-mono)
    #[arg(long, default_value = "inconsolata")]
    font: String,

    /// Contrast enhancement exponent (1.0-5.0)
    #[arg(long, default_value = "2.0")]
    contrast: f32,

    /// Output format (pdf or svg)
    #[arg(long, default_value = "pdf")]
    format: String,
}

fn main() -> Result<()> {
    let args = Args::parse();

    // Read input image
    let image_data = fs::read(&args.input)?;
    println!("Loaded image: {}", args.input.display());

    // Parse configuration from arguments
    let mut config = AsciiConfig::default();
    config.contrast_exponent = args.contrast;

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

    // Parse output format
    config.output_format = match args.format.as_str() {
        "pdf" => artiist_core::config::OutputFormat::Pdf,
        "svg" => artiist_core::config::OutputFormat::Svg,
        _ => {
            eprintln!("Unknown format '{}', using default (PDF)", args.format);
            artiist_core::config::OutputFormat::Pdf
        }
    };

    println!("Converting with config: {:?}", config);

    // Convert image to ASCII
    let output_data = convert(&image_data, &config)?;

    // Write output
    fs::write(&args.output, output_data)?;
    println!("Saved output to: {}", args.output.display());

    Ok(())
}
