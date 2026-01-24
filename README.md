# artiist
ASCII Art Generator, inspired by https://alexharri.com/blog/ascii-rendering

## Usage

```bash
# Text output (default)
artiist input.png -o output.txt

# PNG output (renders via Typst with Tokyo Night color scheme)
artiist input.png -o output.png

# PDF output
artiist input.png -o output.pdf

# SVG output
artiist input.png -o output.svg

# Explicit format override
artiist input.png --format png -o my_art.dat

# Adjust contrast
artiist input.png --contrast 2.5 -o output.png
```

## Output Formats

- **text**: Raw ASCII characters to stdout or file
- **png**: Rendered image with Inconsolata font on dark background (Tokyo Night Storm theme)
- **pdf**: Vector PDF document suitable for printing
- **svg**: Scalable vector graphic

Format is auto-detected from output file extension, or can be set explicitly with `--format`.

## Todo
- [ ] fix contrast issues, right now seems like black background isn't considered whitespace
