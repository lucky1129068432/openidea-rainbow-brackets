Rainbow Brackets colors matching pairs of brackets in the OpenIDEA editor so nested code structure is easier to read at a glance.

## Features

- **Matching pairs share a color.** Parentheses `()`, brackets `[]`, braces `{}`, generic angle brackets `<>`, and HTML/XML/JSX tag delimiters (`<`, `>`, `</`, `/>`) are matched using the syntax tree.
- **12 colors that follow the theme.** Each palette entry has separate dark- and light-theme values, so colors adapt automatically to the active theme.
- **Neighbouring pairs stand out.** Pairing follows the syntax tree, and HTML/JSX opening and closing tags of the same element can share one color across the complete tags.
- **Configurable coloring.** A settings page lets you switch between four 12-color palettes, choose line-based or nesting-depth coloring, and turn individual rules on or off.
- **Matching-pair highlight at the caret.** Place the caret next to `(`, `)`, `[`, `]`, `{`, or `}` and the editor highlights the whole matching pair; nesting is handled, and unmatched or mismatched brackets are ignored.
- **Bracket hover details (off by default).** Hover over `()`, `[]`, or `{}` to see the bracket type, the matching bracket's line and column, and this pair's nesting depth in the editor hover popup; turn it on in the settings page.
- **Nesting depth hints (off by default).** A small number after every opening `(`, `[`, or `{` shows its nesting depth (the outermost bracket is 1); the hints update as the document changes and can be turned on in the settings page.
- **Quick settings access.** Use the `Rainbow Brackets: Open Settings` command or click the Rainbow Brackets status-bar entry to open the settings page.
- **Broad language coverage.** JavaScript/TypeScript/JSX/TSX, Python, CSS/SCSS/LESS/Sass, HTML/XML/Vue, Java, JSON, YAML, Go, Rust, C/C++, PHP, SQL, WebAssembly, and other languages whose editor parser provides bracket nodes.
- **Works out of the box.** Open a supported file and coloring is applied automatically; the settings page is optional.
