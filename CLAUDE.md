# Artiist - ASCII Art Generator

## Project Overview

Artiist is an image-to-ASCII converter that produces high-quality, shape-aware ASCII renderings. Unlike naive approaches that treat characters as pixels, this project uses **multi-dimensional shape vectors** to select characters that follow contours and edges faithfully.

The project outputs professional documents (SVG/PDF) via Typst, making the ASCII art suitable for printing, embedding, or display.

## Architecture

```
artiist/
├── flake.nix                    # Nix development environment
├── .envrc                       # direnv integration
├── Cargo.toml                   # Workspace root
├── README.md
├── CLAUDE.md                    # This file
├── .gitignore
├── crates/
│   ├── artiist-core/            # Core conversion logic (library)
│   │   ├── Cargo.toml
│   │   └── src/
│   ├── artiist-cli/             # CLI binary
│   │   ├── Cargo.toml
│   │   └── src/
│   └── artiist-wasm/            # WASM bindings for web
│       ├── Cargo.toml
│       └── src/
└── web/
    ├── elm.json
    ├── src/
    └── public/
```

### Component Relationships

```
┌─────────────────────────────────────────────────────────────┐
│                         artiist-core                        │
│  ┌─────────────┐   ┌─────────────┐   ┌──────────────────┐   │
│  │   Image     │ → │   Shape     │ → │     Typst        │   │
│  │  Sampling   │   │   Matching  │   │   Generation     │   │
│  └─────────────┘   └─────────────┘   └──────────────────┘   │
└──────────────────────────┬──────────────────────────────────┘
                           │
           ┌───────────────┼───────────────┐
           │               │               │
           ▼               ▼               ▼
    ┌─────────────┐ ┌─────────────┐ ┌─────────────┐
    │ artiist-cli │ │ artiist-wasm│ │   (tests)   │
    │             │ │      ↓      │ │             │
    │  stdin/file │ │   ┌─────┐   │ │  fixtures   │
    │      ↓      │ │   │ Elm │   │ │             │
    │  PDF/SVG    │ │   │ Web │   │ │             │
    └─────────────┘ └───┴─────┴───┘ └─────────────┘
```

## Core Algorithm (from alexharri.com/blog/ascii-rendering)

### The Problem with Naive Approaches

Treating ASCII characters as pixels (mapping lightness → character density) produces blurry, jagged results. The key insight is that **ASCII characters have shape**, and we can exploit this for crisp edges.

### Shape Vector Approach

1. **Define sampling circles** within each grid cell - we use a **6-dimensional** layout:
   ```
   ┌─────────┐
   │ ○   ○   │  Top-left, Top-right (staggered down slightly)
   │   ○   ○ │  Middle-left, Middle-right (staggered up slightly)  
   │ ○   ○   │  Bottom-left, Bottom-right (staggered)
   └─────────┘
   ```
   The circles are staggered and slightly overlapping to cover the cell well.

2. **Generate character shape vectors**: For each ASCII character, sample how much it overlaps each of the 6 circles → produces a 6D vector per character.

3. **Normalize** the shape vectors so they span the full [0,1] range across each dimension.

4. **At render time**: For each grid cell, sample the source image at those 6 circle locations → produces a 6D "sampling vector".

5. **Nearest neighbor search**: Find the character whose shape vector is closest (Euclidean distance) to the sampling vector.

### Contrast Enhancement (Two-Stage)

To make edges pop, apply contrast enhancement to sampling vectors before lookup:

**Stage 1 - Global Contrast Enhancement:**
```rust
// Normalize to [0,1] using max component, apply exponent, denormalize
let max_val = sampling_vector.iter().max();
for v in &mut sampling_vector {
    *v = (*v / max_val).powf(exponent) * max_val;
}
```
This crunches darker values while preserving the lightest component.

**Stage 2 - Directional Contrast Enhancement:**
Uses **external sampling circles** that reach into neighboring cells. When a neighbor is significantly lighter, it pushes down the corresponding internal component.

```
External circles layout (10 total):
      ○ ○ ○ ○
    ○         ○
    ○         ○
      ○ ○ ○ ○
```

Each internal circle is influenced by a subset of external circles based on spatial proximity. This eliminates "staircasing" artifacts at diagonal boundaries.

### Performance Considerations

- **k-d tree** for fast nearest-neighbor lookups in 6D space
- **Caching** with quantized keys (5-6 bits per dimension)
- For real-time rendering: GPU shaders for sampling (not needed for static CLI)

## Crate Responsibilities

### artiist-core (Library)

The publishable crate containing all conversion logic. Zero dependencies on CLI or WASM specifics.

**Key modules:**
- `image`: Image loading, normalization to consistent format (PNG internally)
- `sampling`: Grid creation, sampling circle positions, sample collection
- `shape`: Character shape vector generation, normalization
- `lookup`: k-d tree construction, nearest-neighbor search, caching
- `contrast`: Global and directional contrast enhancement
- `typst`: Typst document generation from ASCII grid
- `font`: Font metrics, supported fonts (Inconsolata, Noto Sans Mono, Roboto Mono)

**Public API sketch:**
```rust
pub struct AsciiConfig {
    pub font: Font,
    pub cell_width: u32,
    pub cell_height: u32,
    pub contrast_exponent: f32,
    pub output_format: OutputFormat,
}

pub fn convert(image: &[u8], config: &AsciiConfig) -> Result<Vec<u8>>;
```

### artiist-cli (Binary)

Thin wrapper providing CLI interface. Depends on `artiist-core`.

```bash
artiist input.png -o output.pdf
artiist input.jpg --font "Noto Sans Mono" --format svg -o output.svg
artiist input.png --contrast 2.5 -o output.pdf
```

### artiist-wasm (WASM Bindings)

Compiles `artiist-core` to WebAssembly with JS-friendly bindings via `wasm-bindgen`.

**Key considerations:**
- Memory management across WASM boundary
- Async-friendly API for large images
- Expose configuration as JS objects

## Fonts

Monospace fonts with Open Font License:
- **Inconsolata** (default) - clean, widely supported
- **Noto Sans Mono** - excellent Unicode coverage
- **Roboto Mono** - slightly wider, good readability

Font files bundled with the crate for consistent character shape vector generation. At render time, we compute cell dimensions based on the chosen font's metrics.

**Critical**: The character shape vectors are **font-specific**. We precompute and store shape vectors for each supported font. Switching fonts means using a different lookup table.

## Typst Integration

Typst generates the final PDF/SVG output. The pipeline:

1. Core produces a grid of `(char, Option<Color>)` tuples
2. Template engine generates Typst markup:
   ```typst
   #set text(font: "Inconsolata", size: 8pt)
   #set page(width: auto, height: auto, margin: 0pt)
   
   #grid(
     columns: 80,
     gutter: 0pt,
     ..characters.map(c => [#c])
   )
   ```
3. Invoke `typst compile` to produce PDF or SVG

**Note on backticks**: The ASCII character set should avoid backticks (`) or escape them properly in Typst markup.

## Restricted ASCII Character Set

We use ~92 printable ASCII characters, excluding:
- Backticks (`) - Typst markup conflicts
- Potentially other problematic characters for the templating system

The restricted set still provides excellent shape coverage across the 6D space.

## Development Workflow

### Prerequisites (via Nix flake)
- Rust toolchain (stable)
- wasm-pack
- Typst CLI
- Elm tooling
- Image libraries (imagemagick deps)

### Common Commands

```bash
# Enter dev environment
nix develop
# or with direnv: just cd into the directory

# Build everything
cargo build --workspace

# Run tests
cargo test --workspace

# Build CLI
cargo build -p artiist-cli --release

# Build WASM
cd crates/artiist-wasm && wasm-pack build --target web

# Run CLI
cargo run -p artiist-cli -- input.png -o output.pdf

# Format
cargo fmt --all

# Lint  
cargo clippy --workspace
```

## Testing Strategy

- **Unit tests**: Shape vector generation, contrast enhancement math, k-d tree correctness
- **Integration tests**: Full pipeline with fixture images
- **Visual regression**: Compare output against golden files (hash-based or perceptual diff)
- **WASM tests**: Browser-based tests via wasm-pack

## Dependencies (Anticipated)

### artiist-core
- `image` - Image loading/manipulation
- `kiddo` or similar - k-d tree implementation
- `typst` library for render
- `serde` - Configuration serialization

### artiist-cli
- `clap` - Argument parsing
- `artiist-core`

### artiist-wasm
- `wasm-bindgen`
- `artiist-core`

## Implementation Phases

### Phase 1: Core Foundation
- [ ] Image loading and normalization
- [ ] Grid/cell calculation based on font metrics
- [ ] Basic sampling (single sample per cell for proof-of-concept)

### Phase 2: Shape Vectors
- [ ] 6D sampling circle positions
- [ ] Character shape vector precomputation for Inconsolata
- [ ] Shape vector normalization
- [ ] Basic nearest-neighbor lookup (brute force first)

### Phase 3: Quality Improvements  
- [ ] Supersampling within circles
- [ ] Global contrast enhancement
- [ ] Directional contrast enhancement with external circles
- [ ] k-d tree for fast lookups

### Phase 4: Output Pipeline
- [ ] Typst template generation
- [ ] PDF output via Typst
- [ ] SVG output via Typst

### Phase 5: CLI Polish
- [ ] Argument parsing
- [ ] Multiple font support
- [ ] Error handling and user feedback

### Phase 6: WASM & Web
- [ ] WASM bindings
- [ ] Elm frontend skeleton
- [ ] File upload → preview workflow
- [ ] Font selection UI

## Design Decisions

1. **Font metrics source**: Extract from font files at build time
2. **Typst invocation**: use Typst as a library
3. **Color support**: Greyscale only
4. **Character set tuning**: None

## References

- [ASCII rendering deep dive](https://alexharri.com/blog/ascii-rendering) - The algorithmic foundation
- [Typst documentation](https://typst.app/docs) - Output generation
- [wasm-bindgen guide](https://rustwasm.github.io/wasm-bindgen/) - WASM integration
