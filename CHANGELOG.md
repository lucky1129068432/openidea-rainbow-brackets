# Changelog

## 0.3.3

### Fixed

- Replaced the plugin icon's gradient elements with lower-case SVG elements so the marketplace's SVG sanitizer no longer produces a mismatched closing tag in the embedded icon.

## 0.3.2

### Added

- When the caret is inside a bracket or tag scope, enclosing pairs can now be highlighted as well. Settings let you show only the nearest pair, show every outer pair, or highlight only when the caret is next to a delimiter.
- Closing hints now also cover generic angle brackets and HTML/JSX/XML tags. You can show the opening line, include a short source excerpt, or display the same number at both ends of a pair. An option to annotate only multiline constructs reduces clutter on short expressions.

### Changed

- OpenIDEA API 1.23 or newer is now required.
- The plugin description, overview, marketplace summary, and plugin-list hover text now always appear in Chinese, including in the English UI. In-editor hover details, inlay hints, and status-bar menus continue to follow the IDE language.

## 0.3.1

### Added

- Added an Appearance setting to show or hide the Rainbow Brackets status-bar shortcut.

### Fixed

- Hiding the status-bar shortcut now overrides the manifest-declared item with an empty runtime item, so the shortcut actually disappears.

### Changed

- `README.md` is now the default Chinese documentation, with a language switcher to the complete English `README.en.md`.

## 0.3.0

### Added

- Live matching-pair highlights and hover details now cover generic angle brackets and HTML/JSX/XML tags. Hovering a tag delimiter, tag name, or attribute appends the tag name, opening/closing/self-closing role, and matching tag location below any language-server hover; live highlights mark the complete paired tag ranges.
- Syntax pairing for live highlights, hover, static coloring, and syntax-confirmed hints now accumulates visible ranges already seen for the same document version in a bounded cache, improving long-range pairing and color stability while scrolling. The cache clears when the document version changes.
- A bracket-type coloring mode that assigns one color to each kind of bracket, and a configurable line color stride for line-based coloring.
- Custom palettes with 1–32 separate dark- and light-theme hex colors. Invalid entries or mismatched list lengths fall back to the Classic palette.
- Per-feature language exclusions for live highlights, hover, and inlay hints, plus minimum/maximum depth and syntax-confirmed-only options for depth hints.
- Optional closing-bracket hints such as `← L12` that identify the matching opening bracket's line. These hints use syntax-confirmed pairs only.
- Markdown fenced code blocks are exposed through the `injections` provider so common embedded languages keep bracket coloring, matching highlights, and hover details.
- Bracket and tag hover details are now enabled by default and can still be disabled from the Editor hints settings page.
- Settings are organized into Appearance, Editor hints, and Language rules pages, with dedicated commands, an editor context-menu entry, and a localized status-bar menu.
- Hover text, inlay-hint tooltips, and the status-bar menu follow the OpenIDEA IDE language and render in Chinese or English automatically.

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
