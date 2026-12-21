# Rainbow Brackets for OpenIDEA

**简体中文** | [English](README.en.md)

按配对给圆括号 `()`、方括号 `[]`、花括号 `{}`、泛型尖括号 `<>` 以及标签分隔符 `<` `>` `</` `/>` 着色的 OpenIDEA 插件，使用 OpenIDEA 的 `syntax-decorations` 扩展点（插件 API 1.20 引入），并通过 `document-highlights` 在光标旁或所在外层作用域中高亮匹配括号对或标签对，通过 `hover` 显示括号及配对详情，通过 `inlay-hints` 显示嵌套层级和可配置的结束括号/标签提示。插件提供 6 套可切换的 12 色内置调色板（经典、柔彩、鲜艳、Solarized、高对比、色弱友好）以及自定义深浅主题颜色列表，每种颜色分别提供深色/浅色主题色值，由宿主随主题自动切换；设置页还可以切换按行、按嵌套深度或按括号类型着色，并单独配置文件类型、悬停、提示和按语言禁用。

## 效果

- **分页设置**：插件设置分为“外观”“编辑器提示”“语言规则”三页。可以选择是否显示状态栏入口、6 套内置调色板或自定义深色/浅色 hex 颜色列表，切换按行、按嵌套深度或按括号类型着色，调整行偏移量，选择作用域高亮的“最近一对 / 全部外层 / 仅直接匹配”模式，并配置结束提示的格式和最小跨行数。`disabledLanguages` 可关闭某种语言的全部功能；`disabledHighlightLanguages`、`disabledHoverLanguages`、`disabledDepthHintLanguages` 可以分别关闭某项功能。
- **光标处及所在作用域匹配括号对高亮**：光标位于 `()`、`[]`、`{}`、泛型 `<>` 或 HTML/JSX/XML 标签分隔符旁边时，插件使用当前文档版本语法树快照中的节点匹配当前括号或标签，并让编辑器高亮配对范围；光标位于括号内部而没有贴着分隔符时，默认高亮包含光标的最内层语法确认括号或标签对，也可选择同时显示全部已知外层配对或关闭作用域高亮。HTML/JSX 标签会高亮对应的完整开始/结束标签，自闭合标签会高亮自身。支持嵌套，未配对或类型不匹配时不显示；字符串、注释和比较运算符不会被误判。语法快照尚未就绪或只包含配对一端时不会回退到原始文本匹配。
- **括号与标签悬停提示**：鼠标指针停在 `()[]{}`、泛型 `<>`、HTML/JSX 标签名或标签分隔符上时，插件会在语言服务器悬停内容下方追加类型、匹配对象位置以及括号对的嵌套层级；标签会显示标签名、开始/结束/自闭合角色和匹配标签位置。默认开启，可在设置页关闭 `hoverInfo`。
- **嵌套层级与结束括号/标签提示**：可在每个开始括号 `()`、`[]`、`{}` 后显示嵌套层级数字，并限制显示的最小/最大层级；开启“仅语法配对”后只显示语法快照确认配对的括号。还可开启结束提示，在语法确认的 `()`、`[]`、`{}`、泛型 `<>` 和 HTML/JSX/XML 标签后显示类似 `← L12`、`← L12 · match status {` 或 `← 2` 的标签；可设置最小跨行数。层级编号样式会在满足条件的配对两端显示相同数字，便于不依赖颜色完成匹配。后两项相关开关默认关闭。
- **快速打开设置**：命令面板提供全部设置和三个分页入口，编辑器右键菜单可以直接打开设置；状态栏 Rainbow Brackets 入口会弹出“外观 / 编辑器提示 / 语言规则 / 全部设置”菜单，也可以在“外观”页关闭该入口。
- 同一对括号始终同色；相邻的括号对使用不同颜色。按行模式按配置的行偏移量在行与行之间循环配色；嵌套深度模式按语法树层级着色；括号类型模式让每种括号使用固定颜色。
- 只依赖编辑器已有的语法树快照（`path / language / version / ranges / nodes`），不读取文件内容，也不需要额外权限（只需要 `editor.read`）。
- 覆盖所有能提供括号语法节点的语言（`languages = ["*"]`）：JavaScript/TypeScript/JSX/TSX、Python、CSS/SCSS/LESS/Sass、HTML/XML/Vue、Java、JSON、YAML、Go、Rust、C/C++、PHP、SQL、WebAssembly 等。高亮和悬停会在同一文档版本内累计已经见过的可见范围，长括号对在滚动过程中更容易保持可配对。
- Markdown 围栏代码块会通过 `injections` 提供者标记为嵌入语言；识别出 JavaScript、TypeScript、Python、HTML、CSS、JSON、YAML、Rust、C/C++、Go、Java、PHP、SQL 等常见语言后，代码块内的括号会继续使用同一套着色、高亮和悬停功能。
- 编辑器内的悬停、标签提示、层级/结束括号提示和状态栏菜单通过 `host::locale()` 读取 OpenIDEA 的界面语言，由 IDE 自动在中文和英文之间切换；状态栏菜单会在语言变化后的下一次插件回调时同步更新。插件概览、插件市场简介和插件列表悬停说明固定显示中文，英文界面下也显示中文。
- 对于使用 Lezer 语法树的语言：HTML/XML/Vue 的标签分隔符（`StartTag`、`StartCloseTag`、`EndTag`、`SelfCloseEndTag`）、JSX/TSX 的标签与 Fragment 分隔符，以及 TypeScript/Rust/C++ 的泛型尖括号（只在其父节点为 `TypeArgList`、`TypeParamList`、`TemplateArgumentList`、`TemplateParameterList` 等泛型容器时着色）也会着色；比较运算符的 `<` `>` 不着色。开启标签整体着色后，同一父元素下的开始/结束标签（含自闭合标签和 JSX Fragment）会用同一种颜色完整着色整个标签范围。

## 工作原理

插件实现 `syntax_decorations::SyntaxDecorations`，在 `src/lib.rs` 中：

1. 收集语法快照里的括号节点：`( ) [ ] { }` 字面节点、泛型容器下的 `<` `>` 字面节点，以及标签节点下的 `StartTag`/`StartCloseTag`/`EndTag`/`JSXStartTag`/`JSXStartCloseTag`/`JSXEndTag`/`SelfCloseEndTag`/`JSXSelfCloseEndTag`；
2. 按父语法节点分组，组内用栈配对开/闭分隔符（标签与尖括号按类别配对）；
3. 跨父节点的残余括号按文档顺序兜底配对；
4. 把每一对括号（或未配对的单个分隔符）作为一个着色单位：按行模式颜色索引 = `(起始行号 × 行偏移量 + 行内序号) % 调色板长度`；嵌套深度模式使用括号起始节点深度；括号类型模式按圆括号、方括号、花括号、尖括号和标签取固定色位。HTML/JSX 标签容器按同一父节点下的开始/结束标签两两配对为一个着色单位，整个标签范围使用同一颜色；
5. 根据设置过滤：`enabled` 关闭或当前语言在 `disabledLanguages` 中时不着色，`matchOnly` 只保留成功配对的着色单位，`angleBrackets`/`tagPairs` 分别控制泛型尖括号与标签整体着色；
6. 只给与请求可见范围（`ranges`）相交的节点生成 `SyntaxMark`（自定义 hex 前景色），最多 10 000 个。自定义调色板可包含 1–32 种颜色，需同时提供数量相同的深色和浅色 `#rrggbb`/`#rrggbbaa` 列表；无效或数量不一致时回退到经典配色。

当前括号对高亮实现 `language_features::LanguageFeatures::document_highlights`（provider 类型 `document-highlights`）：`syntax_decorations` 回调会把语法快照里的 `()[]{}`、泛型 `<>` 和 HTML/JSX/XML 标签节点按文档路径、语言和文档版本缓存下来，并在同一版本内合并已经见过的可见范围（有容量上限）。光标命中语法括号时，插件按类型严格配对并返回两个分隔符范围；命中标签分隔符时，返回对应开始/结束标签的完整范围，自闭合标签只返回自身（`kind = "text"`）。没有直接命中时，`scopeHighlight` 可从同一快照缓存中查找包含光标的配对，按“最近一对”或“全部外层”模式返回，并在每次快照内缓存非标签和标签配对结果。没有语法快照、版本不匹配、关闭插件、未配对或只有配对一端时不会返回高亮，也不会扫描原始文本来猜测。悬停提示实现 `hover::HoverProvider`，复用同一快照和缓存，返回括号类型、匹配位置、嵌套层级，或标签名与匹配标签信息。

内嵌提示实现 `inlay_hints::InlayHints`，数量上限 10 000。普通层级提示仍对文档文本做 `()[]{}` 栈扫描，但只显示指定深度范围；开启“仅语法配对”后，层级提示改由语法快照确认的配对生成，从而排除字符串和注释。结束提示始终要求语法快照确认配对，可覆盖 `()[]{}`、泛型 `<>` 和非自闭合 HTML/JSX/XML 标签；可显示起始行号、压缩空白并限制长度的上下文片段，或显示与开始端相同的层级编号。`closingBracketHintMinLines` 用于只标注跨行结构。为了在大文件中保持流畅，文本层级提示用单遍增量位置计算并在越过可见范围终点后立即停止，上下文片段也会一次扫描只提取需要的起始行。

静态着色的按行模式由绝对行号、行偏移量和行内序号决定。同一文档版本内已经见过的括号和标签会累积到有上限的语法缓存中，静态着色会根据缓存里的配对锚点复用色位；因此先看到开始括号、滚动很远后再看到结束括号时，两端仍可保持同一种颜色。尚未访问过的跨视口区域在首次出现前仍只能使用当前请求计算，缓存超出容量或文档版本变化时会重置。

Markdown 围栏代码块由 `Injections` 导出识别并生成嵌入语言范围。宿主可以在这些范围内调用相应的语法解析器和插件提供者；未识别语言、非围栏嵌入内容以及宿主没有解析器的语言不会进入括号语法快照。命令 `open-settings` 打开插件设置根页，三个分页各有独立命令；状态栏菜单由 `Plugin::activate` 注册，编辑器右键菜单声明在 `plugin.toml` 中。

## 已知限制

- 泛型尖括号依赖父节点名识别，未覆盖所有语言：Java 的 `TypeArguments`/`TypeParameters` 没有独立的 `<` `>` 子节点，无法只给尖括号着色；其他语言若语法树不给括号节点也不会着色。
- 仅支持编辑器提供 Lezer 语法树快照的语言。OpenIDEA 中以 StreamLanguage 解析的语言（如 Kotlin、C#、Shell、Ruby、Swift、Lua、TOML、PowerShell 等）没有节点级语法树，不会着色。Markdown 围栏代码块支持常见且已映射的嵌入语言；未知语言、纯文本和宿主没有对应解析器的代码块仍不会着色。
- 仅在编辑器给出的可见范围和语法快照覆盖的括号上生效；没有语法树细节的语言（如纯文本、部分 Markdown）不会着色。
- 实时配对高亮、作用域高亮和悬停覆盖 `()[]{}`、泛型 `< >` 与 HTML/JSX/XML 标签，全部依赖当前文档版本的语法快照；字符串、注释和比较运算符会被忽略。对于语法快照不可用、尚未见过的视口区域、不完整的语言或只缓存到配对一端的括号，这些功能会保持关闭而不是猜测匹配。尚未开启“仅语法配对”的普通层级提示仍对文本做 `()[]{}` 栈扫描，字符串或注释中的括号会参与层级计算，这是保留的已知限制；开启该选项或使用语法确认的结束提示时则只显示语法确认配对。
- Rainbow Brackets 的悬停内容由宿主追加在语言服务器或 IDE 内置悬停内容下方；插件无法隐藏或替换 OpenIDEA 自带 HTML 文档等服务器内容，这些内容的语言由宿主或对应语言服务决定。
- 静态着色：支持手动填写自定义深色/浅色 hex 列表，但没有交互式取色器（`syntax-decorations` provider 回调拿不到窗口/光标信息，也不会在光标移动时重算）；自定义列表无效或长度不一致时回退到经典配色。内置配色会随深色/浅色主题切换对应色值；可通过各项语言禁用设置关闭全部或单项功能。
- 插件组件使用 OpenIDEA 插件 API 1.23，清单要求 `engines.openidea = "^1.23"`；请使用 API 1.23 或更新版本的 OpenIDEA。
- 这是额外插件，不会替换 OpenIDEA 内置的彩虹括号设置（Color Scheme › Language Defaults › Rainbow brackets）；两者同时开启时会叠加，建议只保留一个。

## 构建

环境：Rust（stable）+ wasm 目标：

```powershell
rustup target add wasm32-wasip2
```

SDK 已内嵌在 `vendor/openidea-plugin`（复制自 OpenIDEA 仓库 tag `v0.1.60` 的 `sdk/rust/openidea-plugin`，Apache-2.0），构建无需克隆整个 IDE 仓库。

```powershell
# 本机没有 MSVC 链接器，需用 GNU 工具链（首次安装）：
# rustup toolchain install stable-x86_64-pc-windows-gnu --profile minimal
# rustup target add wasm32-wasip2 --toolchain stable-x86_64-pc-windows-gnu
$toolchain = "stable-x86_64-pc-windows-gnu"   # 有 MSVC Build Tools 时可省略 +$toolchain
cargo +$toolchain test
cargo +$toolchain build --release --target wasm32-wasip2
New-Item -ItemType Directory -Force dist | Out-Null
Copy-Item target\wasm32-wasip2\release\openidea_rainbow_brackets.wasm dist\plugin.wasm
```

如果安装了 `openidea-plugin` 工具（需与 IDE 版本匹配，如 `--tag v0.1.60`），也可以直接：

```powershell
openidea-plugin build
```

## 在 OpenIDEA 中加载

1. `openidea-plugin link`（或在 `%APPDATA%\ai.l0ng.openidea\plugins\links.json` 的 `paths` 中加入本项目目录）；
2. 重启或打开 **Settings › Plugins**，在 **Linked for development** 里找到 **Rainbow Brackets**，点击 **Review Permissions…** 并允许 `editor.read`；
3. 打开任意代码文件，括号即按层级着色。

修改代码后的循环：`cargo build --release --target wasm32-wasip2` → 复制到 `dist/plugin.wasm` → Settings › Plugins 中对该插件点 **Reload from disk**（或执行 Reload Plugins）。

## 打包、签名与发布

跨机器（换电脑后）打包、签名和发布到 OpenIDEA 插件市场的完整步骤见 [PUBLISHING.md](PUBLISHING.md)。常用命令：

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/build.ps1  # 或 Linux/macOS: bash scripts/build.sh
python scripts/package.py   # 生成 dist/lucky.rainbow-brackets-<version>.oiplugin
python scripts/verify.py    # 用登记公钥验签并检查许可证声明
```

签名私钥不随项目保存，需要单独备份，并通过 `OPENIDEA_KEY_FILE`、`OPENIDEA_KEY_B64` 或默认的 `~/.openidea/lucky.key` 提供。

仓库同时配置了 GitHub Actions 一键发布：在 GitHub 的 **Actions → Publish to OpenIDEA Marketplace → Run workflow** 运行即可（支持 `dry_run` 试跑），详见 [PUBLISHING.md](PUBLISHING.md)。

发布新版本时，请先在 [CHANGELOG.md](CHANGELOG.md) 和 [CHANGELOG.zh-CN.md](CHANGELOG.zh-CN.md) 顶部添加 `## <version>` 小节，插件详情页的 **What's New** 会展示新版本功能；工作流会校验当前版本小节并将英文小节写入 GitHub Release 说明。

## 文件

- `plugin.toml`：插件清单（id `lucky.rainbow-brackets`，贡献 `syntax-decorations`、`document-highlights`、`hover`、`inlay-hints`、`injections` provider，设置分页命令、编辑器右键菜单、状态栏入口、三个设置页与 `editor.read` 权限）
- `settings.schema.json`、`settings.hints.schema.json`、`settings.languages.schema.json`：外观、编辑器提示和语言规则三个设置页定义
- `src/lib.rs`：插件实现
- `README.md`、`README.en.md`：默认中文说明和英文说明
- `vendor/openidea-plugin/`：OpenIDEA Rust 插件 SDK v0.1.60
- `locales/zh-CN.json`：中文翻译（设置文案、命令标题与状态栏提示）
- `scripts/`：构建、打包签名和验签脚本
- `PUBLISHING.md`：跨机器发布与市场登记说明
