Rainbow Brackets colors matching pairs of brackets in the OpenIDEA editor so nested code structure is easier to read at a glance.

## Features

- **Matching pairs share a color.** Parentheses `()`, brackets `[]`, braces `{}`, generic angle brackets `<>`, and HTML/XML/JSX tag delimiters (`<`, `>`, `</`, `/>`) are matched using the syntax tree.
- **Theme-aware colors.** Six built-in 12-color palettes provide separate dark- and light-theme values, and custom palettes can define 1–32 colors with matching dark and light hex lists.
- **Neighbouring pairs stand out.** Pairing follows the syntax tree, and HTML/JSX opening and closing tags of the same element can share one color across the complete tags.
- **Configurable coloring.** Choose a built-in or custom palette, color by line, nesting depth, or bracket type, adjust the line stride, and toggle individual rules.
- **Paged settings and quick entry points.** Settings are split into Appearance, Editor hints, and Language rules pages; the command palette, editor context menu, and status-bar menu open the relevant page directly.
- **Highlight the bracket or tag at the caret.** Next to `()[]{}`, generic `<>`, or an HTML/JSX/XML tag delimiter, the editor highlights the matching brackets or complete tag pair from the syntax-tree snapshot; strings, comments, and comparison operators are ignored.
- **Bracket and tag hover details.** Enabled by default; hover popups show the bracket type, matching location, and nesting depth, or the tag name, opening/closing/self-closing role, and matching tag location.
- **Depth and closing-bracket hints (off by default).** Show nesting depth after opening brackets, optionally limit the depth range or require syntax-confirmed pairing, and show a label such as `← L12` after a closing bracket to identify its opening line.
- **Fine-grained language controls.** `disabledLanguages` turns all features off for a language, while separate settings disable live highlights, hover, or inlay hints; every list supports `*`.
- **More stable long-range pairing and colors.** Highlights, hover, static coloring, and syntax-confirmed hints accumulate visible ranges already seen for the same document version in a bounded cache that clears when the version changes.
- **Automatic localization.** Hover text, inlay-hint tooltips, and the status-bar menu follow the OpenIDEA IDE language and render in Chinese or English automatically.
- **Fast on large files.** Text-based depth hints use one incremental pass that stops at the end of the visible range, and syntax pairing and hint output are bounded.
- **Quick settings access.** Use the `Rainbow Brackets: Open Settings` command or click the Rainbow Brackets status-bar entry to open the settings page.
- **Broad language coverage.** JavaScript/TypeScript/JSX/TSX, Python, CSS/SCSS/LESS/Sass, HTML/XML/Vue, Java, JSON, YAML, Go, Rust, C/C++, PHP, SQL, WebAssembly, and other languages whose editor parser provides bracket nodes.
- **Markdown code blocks.** Markdown fenced code blocks are exposed as embedded languages, so common code blocks keep bracket coloring, highlights, and hover details.
- **Works out of the box.** Open a supported file and coloring is applied automatically; the settings page is optional.
