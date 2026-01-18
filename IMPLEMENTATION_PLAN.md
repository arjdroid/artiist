# Implementation Plan: Shape-Aware ASCII Renderer

Based on the algorithm from [alexharri.com/blog/ascii-rendering](https://alexharri.com/blog/ascii-rendering).

## Overview

The core insight is that ASCII characters have **shape**, not just density. By representing both characters and image regions as 6-dimensional vectors (based on sampling circles), we can find characters that follow contours and edges faithfully.

## Phase 1: Image Loading & Grid Setup
**Module: `crates/artiist-core/src/image.rs`**

1. Load image using the `image` crate, convert to grayscale
2. Calculate grid dimensions based on:
   - Image dimensions (width × height)
   - Character cell size (e.g., 8×16 pixels for typical monospace font)
   - Grid cells = image_size / cell_size

## Phase 2: Sampling Circle Geometry
**Module: `crates/artiist-core/src/sampling.rs`**

Define the 6 internal sampling circles in a staggered 2×3 layout:
```
┌─────────────┐
│  ○     ○    │  (0,1) (1,1) - top row, staggered down
│    ○     ○  │  (0,0.5) (1,0.5) - middle row, staggered up
│  ○     ○    │  (0,0) (1,0) - bottom row
└─────────────┘
```

Each circle has:
- Center position (x, y) relative to cell
- Radius (typically ~0.3 × cell_width)

Define the 10 external sampling circles for directional contrast:
```
      ○ ○ ○ ○        (top edge, 4 circles)
    ○         ○      (left/right sides, 2 each)
    ○         ○
      ○ ○ ○ ○        (bottom edge, 4 circles)
```

## Phase 3: Character Shape Vector Generation
**Module: `crates/artiist-core/src/shape.rs`**

1. For each ASCII character in our restricted set (~92 chars, excluding backticks):
   - Render the character to a bitmap using the selected font
   - For each of the 6 internal circles:
     - Count pixels within the circle that are "filled" by the character
     - Divide by total pixels in circle → overlap ratio [0, 1]
   - Result: 6D vector per character

2. **Normalization**: Scale each dimension so values span full [0, 1] range:
   ```rust
   for dim in 0..6 {
       let min = vectors.iter().map(|v| v[dim]).min();
       let max = vectors.iter().map(|v| v[dim]).max();
       for v in &mut vectors {
           v[dim] = (v[dim] - min) / (max - min);
       }
   }
   ```

3. Store shape vectors in a lookup structure (precomputed per font)

## Phase 4: k-d Tree Construction
**Module: `crates/artiist-core/src/lookup.rs`**

1. Build a k-d tree from the ~92 character shape vectors
2. Use the `kiddo` crate for 6-dimensional nearest neighbor search
3. Provide a `find_nearest(sampling_vector: [f32; 6]) -> char` function

## Phase 5: Image Sampling
**Module: `crates/artiist-core/src/sampling.rs` (extended)**

For each grid cell in the source image:
1. Calculate absolute positions of the 6 internal circles
2. For each circle:
   - Sample multiple points within the circle (supersampling)
   - Average the grayscale values → single value [0, 1]
3. Result: 6D sampling vector for this cell

Also sample the 10 external circles (reaching into neighboring cells) for directional contrast.

## Phase 6: Contrast Enhancement
**Module: `crates/artiist-core/src/contrast.rs`**

### Global Contrast Enhancement
```rust
fn enhance_global(v: &mut [f32; 6], exponent: f32) {
    let max_val = v.iter().cloned().fold(0.0, f32::max);
    if max_val > 0.0 {
        for x in v.iter_mut() {
            *x = (*x / max_val).powf(exponent) * max_val;
        }
    }
}
```

### Directional Contrast Enhancement
- For each internal circle, define which external circles influence it
- If an external circle samples a significantly lighter area, push down the corresponding internal value
- This eliminates "staircasing" at diagonal edges

Mapping of external circles to internal circles based on spatial proximity:
```
Internal[0] (top-left) ← External[top-left corners + left side]
Internal[1] (top-right) ← External[top-right corners + right side]
... etc
```

## Phase 7: Conversion Pipeline
**Module: `crates/artiist-core/src/lib.rs`**

Orchestrate the full pipeline:
```rust
pub fn convert(image_data: &[u8], config: &AsciiConfig) -> Result<Vec<u8>> {
    // 1. Load and prepare image
    let img = load_image(image_data)?;

    // 2. Load precomputed character shape vectors for font
    let shape_vectors = load_shape_vectors(config.font);
    let kdtree = build_kdtree(&shape_vectors);

    // 3. Calculate grid
    let grid = calculate_grid(&img, config.cell_width, config.cell_height);

    // 4. For each cell, sample and find best character
    let mut ascii_grid: Vec<Vec<char>> = Vec::new();
    for row in 0..grid.rows {
        let mut row_chars = Vec::new();
        for col in 0..grid.cols {
            // Sample internal circles
            let mut sampling_vec = sample_cell(&img, row, col, &grid);

            // Sample external circles for directional contrast
            let external_samples = sample_external(&img, row, col, &grid);

            // Apply contrast enhancement
            enhance_global(&mut sampling_vec, config.contrast_exponent);
            enhance_directional(&mut sampling_vec, &external_samples);

            // Find nearest character
            let ch = kdtree.find_nearest(&sampling_vec);
            row_chars.push(ch);
        }
        ascii_grid.push(row_chars);
    }

    // 5. Generate Typst document
    let typst_source = generate_typst(&ascii_grid, config);

    // 6. Compile to PDF/SVG
    let output = compile_typst(&typst_source, config.output_format)?;

    Ok(output)
}
```

## Phase 8: Typst Output Generation
**Module: `crates/artiist-core/src/typst_gen.rs`**

Generate Typst markup from the ASCII grid:
```typst
#set text(font: "Inconsolata", size: 8pt)
#set page(width: auto, height: auto, margin: 0pt)

#grid(
  columns: 80,
  gutter: 0pt,
  ..characters.map(c => [#c])
)
```

Use the `typst` crate as a library to compile to PDF or SVG.

## Implementation Order

1. **image.rs** - Image loading (simple, foundational)
2. **sampling.rs** - Circle geometry and sampling logic
3. **shape.rs** - Character shape vector generation
4. **lookup.rs** - k-d tree wrapper
5. **contrast.rs** - Enhancement algorithms
6. **typst_gen.rs** - Output generation
7. **lib.rs** - Wire everything together

## Dependencies

```toml
# In artiist-core/Cargo.toml
image = "0.25"        # Image loading/manipulation
kiddo = "4"           # k-d tree for nearest neighbor
ab_glyph = "0.2"      # Font rendering for shape vectors
typst = "0.12"        # Document generation
```

## Restricted ASCII Character Set

~92 printable ASCII characters, excluding:
- Backticks (`) - Typst markup conflicts
- Other problematic characters for templating

The restricted set still provides excellent shape coverage across the 6D space.
