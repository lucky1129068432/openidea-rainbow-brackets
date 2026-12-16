Rainbow Brackets colors matching pairs of brackets in the OpenIDEA editor so nested code structure is easier to read at a glance.

## Features

- **Matching pairs share a color.** Parentheses `()`, brackets `[]`, braces `{}`, generic angle brackets `<>`, and HTML/XML/JSX tag delimiters (`<`, `>`, `</`, `/>`) are matched using the syntax tree.
- **12 colors that follow the theme.** Each palette entry has separate dark- and light-theme values, so colors adapt automatically to the active theme.
- **Neighbouring pairs stand out.** Pairing follows the syntax tree, and HTML/JSX opening and closing tags of the same element can share one color across the complete tags.
- **Configurable coloring.** A settings page lets you switch between six 12-color palettes (Classic, Pastel, Vivid, Solarized, High contrast, Colorblind-friendly), choose line-based or nesting-depth coloring, and turn individual rules on or off.
- **Matching-pair highlight at the caret.** Place the caret next to `(`, `)`, `[`, `]`, `{`, or `}` and the editor highlights the whole matching pair using bracket nodes from the current syntax-tree snapshot; brackets in strings and comments are ignored, and nothing is highlighted when no matching snapshot is available.
- **Bracket hover details (off by default).** Hover over `()`, `[]`, or `{}` to see the bracket type, the matching bracket's line and column, and this pair's nesting depth in the editor hover popup, matched through the syntax-tree snapshot; turn it on in the settings page.
- **Nesting depth hints (off by default).** A small number after every opening `(`, `[`, or `{` shows its nesting depth (the outermost bracket is 1); the hints update as the document changes and can be turned on in the settings page.
- **Disable per language.** A comma-separated `disabledLanguages` setting turns all features off for selected editor language IDs (for example `json, yaml, markdown`), with `*` disabling every language.
- **Fast on large files.** Nesting-depth hints use a single incremental pass that stops at the end of the visible range, and bracket-pair highlights and hover reuse a cache for the current document version.
- **Quick settings access.** Use the `Rainbow Brackets: Open Settings` command or click the Rainbow Brackets status-bar entry to open the settings page.
- **Broad language coverage.** JavaScript/TypeScript/JSX/TSX, Python, CSS/SCSS/LESS/Sass, HTML/XML/Vue, Java, JSON, YAML, Go, Rust, C/C++, PHP, SQL, WebAssembly, and other languages whose editor parser provides bracket nodes.
- **Works out of the box.** Open a supported file and coloring is applied automatically; the settings page is optional.
