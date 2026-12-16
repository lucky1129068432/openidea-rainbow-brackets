# Rainbow Brackets for OpenIDEA

按配对给圆括号 `()`、方括号 `[]`、花括号 `{}`、泛型尖括号 `<>` 以及标签分隔符 `<` `>` `</` `/>` 着色的 OpenIDEA 插件，使用 OpenIDEA 的 `syntax-decorations` 扩展点（插件 API 1.20 引入），并通过 `document-highlights` 在光标旁高亮当前匹配括号对，通过 `hover` 显示括号及配对详情，通过 `inlay-hints` 在每个开始括号后显示嵌套层级数字。插件提供 6 套可切换的 12 色调色板（经典、柔彩、鲜艳、Solarized、高对比、色弱友好），每种颜色分别提供深色/浅色主题色值，由宿主随主题自动切换；设置页还可以切换着色模式、配对/泛型尖括号/标签整体着色、悬停提示、层级数字提示、按语言禁用等开关，并可通过命令或状态栏入口快速打开。

## 效果

- **设置页可配置**：通过插件设置页开关全部着色、只给配对括号着色、泛型尖括号、HTML/JSX 标签整体着色、括号悬停提示和嵌套层级数字提示（后两者默认关闭，可在设置页开启），选择 6 套 12 色配色（经典/柔彩/鲜艳/Solarized/高对比/色弱友好）与两种着色模式（按行/嵌套深度），还可以用 `disabledLanguages` 按编辑器语言 ID 禁用全部功能。
- **光标处匹配括号对高亮**：光标位于 `(`、`)`、`[`、`]`、`{`、`}` 旁边时，插件使用当前文档版本语法树快照中的括号节点匹配当前括号，并让编辑器高亮整对括号（使用宿主标准的文本高亮，不改变符号本身的语法颜色）；支持嵌套，未配对或类型不匹配时不显示这种匹配高亮，字符串和注释里的括号不会被匹配。语法快照尚未就绪时不会回退到原始文本匹配。
- **括号悬停提示**：鼠标指针停在 `()`、`[]`、`{}` 上时，在悬停弹窗中显示括号类型、匹配括号的符号与行列位置（从 1 开始）以及这对括号的嵌套层级；匹配基于语法快照，字符串和注释里的括号不会干扰配对；语法快照不可用时显示“未找到匹配的括号”。默认关闭，可在设置页开启 `hoverInfo`。
- **嵌套层级数字提示**：在每个开始括号 `(`、`[`、`{` 后显示一个内联小数字，表示当前嵌套层级（最外层为 1）；只对可见范围内的开始括号生成提示，随文档变化实时更新。默认关闭，可在设置页开启 `depthHints`。
- **快速打开设置**：命令面板中的 `Rainbow Brackets: Open Settings` 命令和右下角状态栏的 Rainbow Brackets 入口都会打开插件设置页。
- 同一对括号始终同色；相邻的括号对使用不同颜色，按行模式下 12 种颜色在文件的行与行之间分散循环；嵌套深度模式下按括号在语法树中的嵌套层级着色。
- 只依赖编辑器已有的语法树快照（`path / language / version / ranges / nodes`），不读取文件内容，也不需要额外权限（只需要 `editor.read`）。
- 覆盖所有能提供括号语法节点的语言（`languages = ["*"]`）：JavaScript/TypeScript/JSX/TSX、Python、CSS/SCSS/LESS/Sass、HTML/XML/Vue、Java、JSON、YAML、Go、Rust、C/C++、PHP、SQL、WebAssembly 等。
- 对于使用 Lezer 语法树的语言：HTML/XML/Vue 的标签分隔符（`StartTag`、`StartCloseTag`、`EndTag`、`SelfCloseEndTag`）、JSX/TSX 的标签与 Fragment 分隔符，以及 TypeScript/Rust/C++ 的泛型尖括号（只在其父节点为 `TypeArgList`、`TypeParamList`、`TemplateArgumentList`、`TemplateParameterList` 等泛型容器时着色）也会着色；比较运算符的 `<` `>` 不着色。开启标签整体着色后，同一父元素下的开始/结束标签（含自闭合标签和 JSX Fragment）会用同一种颜色完整着色整个标签范围。

## 工作原理

插件实现 `syntax_decorations::SyntaxDecorations`，在 `src/lib.rs` 中：

1. 收集语法快照里的括号节点：`( ) [ ] { }` 字面节点、泛型容器下的 `<` `>` 字面节点，以及标签节点下的 `StartTag`/`StartCloseTag`/`EndTag`/`JSXStartTag`/`JSXStartCloseTag`/`JSXEndTag`/`SelfCloseEndTag`/`JSXSelfCloseEndTag`；
2. 按父语法节点分组，组内用栈配对开/闭分隔符（标签与尖括号按类别配对）；
3. 跨父节点的残余括号按文档顺序兜底配对；
4. 把每一对括号（或未配对的单个分隔符）作为一个着色单位：按行模式按行内出现顺序依次取色，颜色索引 = `(起始行号 × 7 + 行内序号) % 12`；嵌套深度模式下颜色索引 = 括号起始节点深度 `% 12`。HTML/JSX 标签容器按同一父节点下的开始/结束标签两两配对为一个着色单位，整个标签范围使用同一颜色；
5. 根据设置过滤：`enabled` 关闭或当前语言在 `disabledLanguages` 中时不着色，`matchOnly` 只保留成功配对的着色单位，`angleBrackets`/`tagPairs` 分别控制泛型尖括号与标签整体着色；
6. 只给与请求可见范围（`ranges`）相交的节点生成 `SyntaxMark`（自定义 hex 前景色），最多 10 000 个。

当前括号对高亮实现 `language_features::LanguageFeatures::document_highlights`（provider 类型 `document-highlights`）：`syntax_decorations` 回调会把当前语法快照里的 `()[]{}` 括号节点按文档路径、语言和文档版本缓存下来；光标在当前字符或前一个字符命中 `()[]{}` 时，插件要求该括号存在于同文档版本的语法快照中，再只对这些语法括号节点按类型严格配对，返回两个括号各自的范围（`kind = "text"`，不输出 `"write"` 类型）；没有语法快照、版本不匹配、关闭插件或括号未配对时不返回高亮，也不会退化为扫描原始文档字节。悬停提示实现 `hover::HoverProvider`，使用同一语法快照和配对缓存返回括号类型、配对位置和嵌套层级的中文 Markdown。嵌套层级提示实现 `inlay_hints::InlayHints`，在可见范围（含端点）内的每个开始括号后返回等级为 `other` 的提示，数量上限 10 000；目前层级提示仍对文档文本做 `()[]{}` 栈扫描，不读取语法树。为了在大文件中保持流畅，层级提示用单遍增量位置计算并在越过可见范围终点后立即停止；高亮和悬停复用最近文档版本的括号配对缓存，文档版本或语法快照变化时自动清空。命令 `open-settings` 调用 `host::open_settings(None)`，状态栏入口声明在 `plugin.toml` 中，点击即执行该命令；`settings` 贡献不用修改。

颜色由绝对行号和行内序号决定，不依赖可见视口在文档中的偏移，因此正常纵向滚动时同一行上的括号颜色保持稳定（快照对可见范围的整行内容都会给出节点，快照上限 8 192 个节点）。如果一对括号跨越很远、滚动到只剩闭括号可见而开括号已不在快照中，该闭括号会作为未配对单位按当前行重新取色。

## 已知限制

- 泛型尖括号依赖父节点名识别，未覆盖所有语言：Java 的 `TypeArguments`/`TypeParameters` 没有独立的 `<` `>` 子节点，无法只给尖括号着色；其他语言若语法树不给括号节点也不会着色。
- 仅支持编辑器提供 Lezer 语法树快照的语言。OpenIDEA 中以 StreamLanguage 解析的语言（如 Kotlin、C#、Shell、Ruby、Swift、Lua、TOML、PowerShell 等）没有节点级语法树，不会着色；Markdown 内嵌代码块中的括号同样不在语法快照内。
- 仅在编辑器给出的可见范围和语法快照覆盖的括号上生效；没有语法树细节的语言（如纯文本、部分 Markdown）不会着色。
- 括号对高亮和括号悬停提示只处理 `()[]{}`，使用当前文档版本的语法快照中对应的括号节点配对，不处理泛型尖括号 `< >` 与 HTML/JSX 标签（它们仍由静态语法着色处理）；因此字符串或注释中的括号会被忽略。对于语法快照不可用或快照不完整的语言/区域，这两个功能会保持关闭而不是猜测匹配。嵌套层级提示仍对文本做 `()[]{}` 栈扫描，字符串或注释中的括号会参与层级计算，这是当前版本的已知限制。不匹配的括号不会高亮，悬停时显示“未找到匹配的括号”，高亮样式由宿主的文本类型决定。
- 静态着色：不支持任意自定义 hex 配色等交互能力（`syntax-decorations` provider 回调拿不到窗口/光标信息，也不会在光标移动时重算）；配色从 6 套内置调色板中选择，会随深色/浅色主题切换对应色值；可通过 `disabledLanguages` 按语言关闭全部功能。
- 设置通过主机设置 API 读取；如果 IDE 版本低于 API 1.21，设置页中的选项展示能力不可用，请使用 1.21+ 的 OpenIDEA。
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

- `plugin.toml`：插件清单（id `lucky.rainbow-brackets`，贡献 `syntax-decorations`、`document-highlights`、`hover`、`inlay-hints` provider，`open-settings` 命令、状态栏入口、设置页与 `editor.read` 权限）
- `settings.schema.json`：设置页定义（开关、配色和着色模式）
- `src/lib.rs`：插件实现和单元测试
- `vendor/openidea-plugin/`：OpenIDEA Rust 插件 SDK v0.1.60
- `locales/zh-CN.json`：中文翻译（设置文案、命令标题与状态栏提示）
- `scripts/`：构建、打包签名和验签脚本
- `PUBLISHING.md`：跨机器发布与市场登记说明
