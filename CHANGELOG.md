# Changelog

## 0.2.0

### Added

- Plugin settings page with switches for enabling the plugin, coloring matched pairs only, generic angle brackets, and whole HTML/JSX tag pairs.
- Six 12-color palettes: Classic, Pastel, Vivid, Solarized, High contrast, and Colorblind-friendly, each with dark and light theme values.
- Two coloring modes: line-based (spreads colors across lines and positions) and nesting depth.
- HTML/JSX opening and closing tag pairs (including fragments and self-closing tags) now color the complete tag ranges with one shared color.
- Live matching-pair highlight: when the caret is next to `(`, `)`, `[`, `]`, `{`, or `}`, both brackets of the matched pair are highlighted using the editor's occurrence highlight, with nesting-aware matching and no highlight for unmatched or mismatched brackets. Matching uses bracket nodes from the current syntax-tree snapshot, so brackets inside strings or comments are ignored; when no snapshot is available for the document version, the highlight stays off instead of scanning raw text.
- Bracket hover details (off by default): hover over `()`, `[]`, or `{}` to see the bracket type, the matching bracket's line and column, and the pair's nesting depth; matching uses the same syntax-tree snapshot, and the details are hidden when no snapshot is available. Enable it in the settings page.
- Nesting depth inlay hints (off by default): show a small number after every opening `(`, `[`, or `{` indicating its nesting depth; enable it in the settings page.
- A `Rainbow Brackets: Open Settings` command and a status-bar entry that open the plugin's settings page.
- A `disabledLanguages` setting that turns all plugin features off for selected editor language IDs (comma-separated, case-insensitive, `*` for all languages).
- Performance improvements for large files: nesting-depth hints now scan in a single pass with incremental UTF-16 positions and stop at the end of the visible range, while bracket-pair highlights and hover lookups reuse a cache for the current document version.

## 0.1.0

Initial release.

- Matching bracket pairs share a color using the syntax tree: `()`, `[]`, `{}`, generic `<>`, and HTML/XML/JSX tag delimiters.
- 12 theme-aware colors with separate dark and light variants.
- Neighbouring pairs stand out; each line advances by 7 palette steps.
- Broad language coverage: JavaScript/TypeScript/JSX/TSX, Python, CSS/SCSS/LESS/Sass, HTML/XML/Vue, Java, JSON, YAML, Go, Rust, C/C++, PHP, SQL, WebAssembly, and other languages whose editor parser provides bracket nodes.
