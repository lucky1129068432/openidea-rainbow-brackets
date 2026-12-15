Rainbow Brackets colors matching pairs of brackets in the OpenIDEA editor so nested code structure is easier to read at a glance.

## Features

- **Matching pairs share a color.** Parentheses `()`, brackets `[]`, braces `{}`, generic angle brackets `<>`, and HTML/XML/JSX tag delimiters (`<`, `>`, `</`, `/>`) are matched using the syntax tree.
- **12 colors that follow the theme.** Each palette entry has separate dark- and light-theme values, so colors adapt automatically to the active theme.
- **Neighbouring pairs stand out.** Pairs on the same line cycle through consecutive colors, and each line advances by 7 palette steps, spreading colors across the file.
- **Broad language coverage.** JavaScript/TypeScript/JSX/TSX, Python, CSS/SCSS/LESS/Sass, HTML/XML/Vue, Java, JSON, YAML, Go, Rust, C/C++, PHP, SQL, WebAssembly, and other languages whose editor parser provides bracket nodes.
- **No configuration required.** Open a supported file and coloring is applied automatically.
