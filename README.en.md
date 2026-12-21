# Rainbow Brackets for OpenIDEA

[简体中文](README.md) | **English**

Rainbow Brackets is an OpenIDEA plugin that colors matching parentheses `()`, square brackets `[]`, curly braces `{}`, generic angle brackets `<>`, and HTML/JSX/XML tag delimiters (`<`, `>`, `</`, `/>`). It uses OpenIDEA's `syntax-decorations` extension point introduced in plugin API 1.20, highlights the matching bracket or tag pair when the caret is next to a delimiter or inside its scope through `document-highlights`, adds bracket and tag details through `hover`, and provides nesting-depth and configurable closing-bracket/tag hints through `inlay-hints`. The plugin includes six 12-color built-in palettes (Classic, Pastel, Vivid, Solarized, High contrast, and Colorblind-friendly) plus custom dark/light color lists. Each color has separate dark- and light-theme values selected by the host. Settings also control line-based, nesting-depth, and bracket-type coloring, tag coloring, hover, inlay hints, and language exclusions.

## Features

- **Paged settings.** Settings are organized into Appearance, Editor hints, and Language rules. You can show or hide the status-bar entry, choose one of six built-in palettes or a custom dark/light hex list, switch between line, nesting-depth, and bracket-type coloring, adjust the line stride, choose between nearest-pair, all-enclosing-pairs, and direct-match-only scope highlighting, and configure the closing-hint label and minimum line span. `disabledLanguages` disables every feature for selected languages; `disabledHighlightLanguages`, `disabledHoverLanguages`, and `disabledDepthHintLanguages` disable individual features.
- **Matching-pair highlight at the caret and around it.** When the caret is next to `()`, `[]`, `{}`, generic `<>`, or an HTML/JSX/XML tag delimiter, the plugin matches the current bracket or tag using nodes from the current syntax-tree snapshot and highlights the pair. When the caret is inside a scope without touching a delimiter, the default setting highlights the innermost syntax-confirmed bracket or tag pair containing it; you can also show every known enclosing pair or turn scope highlighting off. HTML/JSX tags highlight the complete opening and closing tag ranges; self-closing tags highlight themselves. Nesting is supported, and unmatched or mismatched delimiters are not highlighted. Brackets in strings and comments and comparison operators are not treated as matches. There is no raw-text fallback when a syntax snapshot is unavailable or contains only one endpoint of a pair.
- **Bracket and tag hover details.** Hover over `()[]{}`, generic `<>`, an HTML/JSX tag name, an attribute, or a tag delimiter to append the bracket or tag type, matching location, and nesting depth below any language-server hover. Tags show the tag name, opening/closing/self-closing role, and matching tag location. This is enabled by default and can be disabled with `hoverInfo`.
- **Nesting-depth and closing-bracket/tag hints.** Show a nesting-depth number after each opening `()`, `[]`, or `{}` bracket, optionally limited to a minimum and maximum depth or to syntax-confirmed pairs. Closing hints can show `← L12`, `← L12 · match status {`, or `← 2` after syntax-confirmed `()`, `[]`, `{}`, generic `<>`, and HTML/JSX/XML tags, with a configurable minimum line span. The depth style also places the same number at both ends of eligible pairs for matching without relying on color. These two hint families are off by default.
- **Quick settings access.** The command palette provides all settings and the three page-specific commands, and the editor context menu can open settings directly. The Rainbow Brackets status-bar entry opens an Appearance / Editor hints / Language rules / All settings menu and can be hidden from the Appearance page.
- Matching open and close delimiters always share a color, while neighboring pairs use different colors. Line mode cycles colors using the configured line stride, nesting-depth mode follows syntax-tree depth, and bracket-type mode gives each bracket kind a fixed palette position.
- The plugin relies only on the editor's syntax-tree snapshot (`path / language / version / ranges / nodes`) and requests no additional capabilities beyond `editor.read`.
- Supported languages cover any language whose parser exposes bracket nodes (`languages = ["*"]`), including JavaScript/TypeScript/JSX/TSX, Python, CSS/SCSS/LESS/Sass, HTML/XML/Vue, Java, JSON, YAML, Go, Rust, C/C++, PHP, SQL, and WebAssembly. Highlights and hover reuse accumulated visible ranges for the same document version, improving long-range pairing while scrolling.
- Markdown fenced code blocks are exposed as embedded languages through the `injections` provider. Common languages such as JavaScript, TypeScript, Python, HTML, CSS, JSON, YAML, Rust, C/C++, Go, Java, PHP, and SQL keep bracket coloring, highlights, and hover inside code fences.
- In-editor hover text, tag details, depth/closing-hint tooltips, and the status-bar menu read `host::locale()` and automatically render in Chinese or English according to the OpenIDEA IDE language. The status-bar menu refreshes on the next plugin callback after a language change. The plugin overview, marketplace summary, and plugin-list hover description always appear in Chinese, including in the English UI.
- For Lezer-based languages, tag delimiters (`StartTag`, `StartCloseTag`, `EndTag`, `SelfCloseEndTag`), JSX/TSX tag and Fragment delimiters, and generic angle brackets in TypeScript/Rust/C++ are colored when their parent is a generic container such as `TypeArgList`, `TypeParamList`, `TemplateArgumentList`, or `TemplateParameterList`. Comparison operators are ignored. With whole-tag coloring enabled, opening and closing tags under the same parent share one color across the complete tag ranges, including self-closing tags and JSX Fragments.

## How it works

The plugin implements `syntax_decorations::SyntaxDecorations` in `src/lib.rs`:

1. It collects bracket nodes from the syntax snapshot: literal `( ) [ ] { }` tokens, `<` and `>` tokens inside generic containers, and `StartTag` / `StartCloseTag` / `EndTag` / `JSXStartTag` / `JSXStartCloseTag` / `JSXEndTag` / `SelfCloseEndTag` / `JSXSelfCloseEndTag` nodes inside tag containers.
2. Delimiters are grouped by parent syntax node and paired with a stack (tag and generic delimiters are paired by kind).
3. Remaining delimiters whose partners have a different parent fall back to document-order pairing.
4. Each pair, or unmatched delimiter, becomes a color unit. In line mode the palette index is `(start line × line stride + ordinal in line) % palette length`; nesting-depth mode uses the starting node depth; bracket-type mode uses fixed positions for parentheses, square brackets, braces, angle brackets, and tags. HTML/JSX tag containers under the same parent are grouped as an opening/closing unit and color the complete tag range.
5. Settings filter the output: `enabled` and `disabledLanguages` can disable coloring, `matchOnly` keeps only paired units, and `angleBrackets` / `tagPairs` control generic angle brackets and whole-tag coloring.
6. Only nodes intersecting the requested visible ranges receive `SyntaxMark` foreground colors, with a limit of 10,000 marks. Custom palettes accept 1–32 colors with matching dark and light `#rrggbb` / `#rrggbbaa` lists; invalid or mismatched lists fall back to Classic.

Matching-pair highlights use `language_features::LanguageFeatures::document_highlights` (`document-highlights`). The `syntax_decorations` callback caches `()[]{}`, generic `<>`, and HTML/JSX/XML tag nodes by document path, language, and version, merging visible ranges already seen for the same version within a bounded cache. A bracket target is paired strictly by kind and returns both delimiter ranges. A tag target returns the complete opening and closing tag ranges, or the tag itself for a self-closing tag (`kind = "text"`). When there is no direct hit, `scopeHighlight` searches the same cached snapshot for pairs containing the caret and returns either the nearest pair or every enclosing pair; non-tag and tag pairings are cached for each snapshot. Without a matching snapshot, with a stale version, when the plugin is disabled, when the target is unmatched, or when only one endpoint is cached, nothing is returned and raw text is never scanned to guess a pair. Hover uses `hover::HoverProvider` with the same snapshot and cache to return the bracket type, matching location, and nesting depth, or tag name and matching-tag details.

Inlay hints use `inlay_hints::InlayHints` with a 10,000-hint limit. Normal depth hints scan `()[]{}` with a stack over document text but only emit the configured depth range. With syntax-confirmed-only enabled, depth hints use pairs confirmed by the syntax snapshot, excluding brackets inside strings and comments. Closing hints always require a syntax-confirmed pair and cover `()[]{}`, generic `<>`, and non-self-closing HTML/JSX/XML tags. They can show the opening line, a whitespace-collapsed and length-limited source excerpt, or the same depth number as the opening end. `closingBracketHintMinLines` limits labels to longer constructs. Text-based depth hints use a single incremental pass and stop after the visible-range endpoint, while context excerpts collect only the needed opening lines in one additional pass.

Static line coloring uses absolute line numbers, the configured line stride, and the in-line ordinal. Bracket and tag nodes seen for the same document version accumulate in a bounded syntax cache, and static coloring reuses pairing anchors from that cache. A pair whose opening bracket was seen earlier can therefore keep the same color after scrolling to its closing bracket. Unvisited off-screen regions still use the current request when first displayed; exceeding cache capacity or changing the document version resets the cache.

Markdown fenced code blocks are recognized by the `Injections` export and emitted as embedded-language ranges. The host can run the corresponding parser and plugin providers inside those ranges. Unknown fence languages, non-fenced embedded content, and languages without a host parser are not included in the bracket syntax snapshot. The `open-settings` command opens the settings root, each settings page has its own command, `Plugin::activate` registers the status-bar menu, and the editor context-menu entry is declared in `plugin.toml`.

## Known limitations

- Generic angle-bracket detection depends on parent-node names and does not cover every language. Java's `TypeArguments` / `TypeParameters` do not expose separate `<` and `>` child nodes, so only the angle brackets cannot be colored there. Other languages that do not expose bracket nodes are also unsupported.
- Only languages with a Lezer syntax-tree snapshot are supported. StreamLanguage languages such as Kotlin, C#, Shell, Ruby, Swift, Lua, TOML, and PowerShell have no node-level syntax tree and are not colored. Markdown fenced blocks support common mapped embedded languages; unknown languages, plain text, and code blocks without a host parser are still unsupported.
- Features operate only within visible ranges and syntax nodes supplied by the editor. Languages without detailed syntax trees, such as plain text and some Markdown content, are not colored.
- Live highlights, scope highlights, and hover cover `()[]{}`, generic `<>`, and HTML/JSX/XML tags, and all depend on the current document version's syntax snapshot. Strings, comments, and comparison operators are ignored. When a snapshot is unavailable, a region has not yet been seen, a language snapshot is incomplete, or only one endpoint has been cached, these features stay off instead of guessing. Normal depth hints without syntax-confirmed-only still scan `()[]{}` in raw text, so brackets inside strings or comments can contribute to depth; syntax-confirmed-only mode and syntax-confirmed closing hints avoid this.
- Rainbow Brackets hover content is appended below language-server or IDE built-in hover content. The plugin cannot hide or replace OpenIDEA's built-in HTML documentation or other server hover text; that content's language is controlled by the host or language service.
- Static coloring accepts manually entered custom dark/light hex lists but has no interactive color picker (`syntax-decorations` receives no window or caret information and is not recomputed on caret movement). Invalid or mismatched custom lists fall back to Classic. Built-in palettes follow dark and light themes; language settings can disable all or individual features.
- The plugin component uses OpenIDEA plugin API 1.23, and its manifest requires `engines.openidea = "^1.23"`; use OpenIDEA with API 1.23 or newer.
- This is an additional plugin and does not replace OpenIDEA's built-in Rainbow brackets setting under Color Scheme › Language Defaults. Running both at once overlays the effects; keeping only one enabled is recommended.

## Build

Requirements: Rust stable and the wasm target:

```powershell
rustup target add wasm32-wasip2
```

The SDK is vendored in `vendor/openidea-plugin` (copied from OpenIDEA tag `v0.1.60`, `sdk/rust/openidea-plugin`, Apache-2.0), so building does not require cloning the IDE repository.

```powershell
# If MSVC build tools are unavailable, use the GNU toolchain:
# rustup toolchain install stable-x86_64-pc-windows-gnu --profile minimal
# rustup target add wasm32-wasip2 --toolchain stable-x86_64-pc-windows-gnu
$toolchain = "stable-x86_64-pc-windows-gnu"   # omit +$toolchain when MSVC tools are installed
cargo +$toolchain test
cargo +$toolchain build --release --target wasm32-wasip2
New-Item -ItemType Directory -Force dist | Out-Null
Copy-Item target\wasm32-wasip2\release\openidea_rainbow_brackets.wasm dist\plugin.wasm
```

If the `openidea-plugin` CLI is installed with the matching IDE version (for example `--tag v0.1.60`), you can also run:

```powershell
openidea-plugin build
```

## Load in OpenIDEA

1. Run `openidea-plugin link`, or add this project directory to the `paths` array in `%APPDATA%\ai.l0ng.openidea\plugins\links.json`.
2. Restart OpenIDEA or open **Settings › Plugins**, find **Rainbow Brackets** under **Linked for development**, open **Review Permissions…**, and allow `editor.read`.
3. Open any supported code file and brackets are colored according to the active mode.

After changing code: build with `cargo build --release --target wasm32-wasip2`, copy the result to `dist/plugin.wasm`, then use **Reload from disk** for the plugin under Settings › Plugins (or run Reload Plugins).

## Package, Sign, and Publish

See [PUBLISHING.md](PUBLISHING.md) for the complete cross-machine packaging, signing, and OpenIDEA Marketplace publication procedure. Common commands:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/build.ps1  # Linux/macOS: bash scripts/build.sh
python scripts/package.py   # creates dist/lucky.rainbow-brackets-<version>.oiplugin
python scripts/verify.py    # verifies the signature and license notices with the registered public key
```

The signing private key is not stored in this repository. Back it up separately and provide it through `OPENIDEA_KEY_FILE`, `OPENIDEA_KEY_B64`, or the default `~/.openidea/lucky.key`.

The repository also includes a one-click GitHub Actions workflow: run **Actions → Publish to OpenIDEA Marketplace → Run workflow**. It supports `dry_run`; see [PUBLISHING.md](PUBLISHING.md).

Before publishing a new version, add a `## <version>` section at the top of [CHANGELOG.md](CHANGELOG.md) and [CHANGELOG.zh-CN.md](CHANGELOG.zh-CN.md). The plugin details page uses **What's New** from the changelog, and the workflow validates the current version section and uses the English section for the GitHub Release notes.

## Files

- `plugin.toml`: plugin manifest (`lucky.rainbow-brackets`), contributing `syntax-decorations`, `document-highlights`, `hover`, `inlay-hints`, and `injections` providers, page-specific settings commands, an editor context-menu entry, a status-bar entry, three settings pages, and `editor.read`.
- `settings.schema.json`, `settings.hints.schema.json`, `settings.languages.schema.json`: Appearance, Editor hints, and Language rules settings page schemas.
- `src/lib.rs`: plugin implementation.
- `README.md`, `README.en.md`: Chinese and English project documentation.
- `vendor/openidea-plugin/`: OpenIDEA Rust plugin SDK v0.1.60.
- `locales/zh-CN.json`: Chinese translations for settings, command titles, and status-bar labels.
- `scripts/`: build, package/sign, and verification scripts.
- `PUBLISHING.md`: cross-machine packaging and registry publication guide.
