# AGENTS.md

本文件供在此仓库工作的代码代理阅读。新增或修改插件功能时，必须遵循 OpenIDEA 官方插件开发文档，并保持清单、SDK、宿主能力和实现一致。

## 项目概览

- 这是一个使用 Rust 编写、编译为 `wasm32-wasip2` 组件的 OpenIDEA 插件。
- `src/lib.rs` 是插件实现和单元测试；它实现 `syntax-decorations`、`document-highlights`、`hover`、`inlay-hints` 提供者以及 `open-settings` 命令。
- `plugin.toml` 是插件清单，声明版本、引擎要求、权限、provider、命令、状态栏和设置入口。
- `settings.schema.json` 定义设置页；`locales/zh-CN.json` 保存中文文案。
- `vendor/openidea-plugin/` 是固定版本的 OpenIDEA Rust SDK，以本地路径依赖使用。
- `scripts/` 包含构建、打包签名和验签脚本；发布流程见 `PUBLISHING.md`。

## 官方文档与兼容性

实现功能前先查阅以下文档：

- [快速开始](https://openidea.sh/zh/plugins/quickstart)
- [API 参考](https://openidea.sh/zh/plugins/api)
- [API 版本与兼容](https://openidea.sh/zh/plugins/versioning)
- [语言功能](https://openidea.sh/zh/plugins/guides/language-features)

开发时必须遵守这些规则：

1. 只使用已发布 API 中存在的类型、函数和清单字段，并先在 `vendor/openidea-plugin/wit/` 或 SDK 源码中确认。不要依据未发布的 `main` 分支接口实现功能。
2. 插件清单和代码导出必须同步修改。新增或调整 provider 时，同时检查 `plugin.toml` 的 `[[contributes.providers]]`、对应的 trait 实现和 `register_plugin!`；新增命令时同步命令 ID、处理分支和文案。
3. 按所用功能声明最低且正确的 `engines.openidea`。如果功能需要更新的 API，应整体升级到对应的已发布 SDK tag，并同步更新 `vendor/openidea-plugin/`、`Cargo.toml`、`Cargo.lock`、清单版本要求和测试，不要只手改 WIT 或伪造导出。
4. 遵循最小权限原则。当前插件只需要 `editor.read`；只有实现确实调用受保护宿主接口时，才在 `[capabilities].required` 中增加权限，并说明原因。
5. 官方文档与仓库内 SDK 不一致时，以已发布的官方文档和相匹配的 SDK 版本为准；若无法在不升级 SDK 的情况下实现，先完成明确的 SDK 升级，再实现功能。

## 实现约束

- 编辑路径上的 provider 回调必须快速、确定且有数量上限。只处理请求给出的可见范围或语法快照，不要执行网络请求、阻塞 I/O 或无界扫描；宿主会按较短的时间预算丢弃或中断慢调用。
- `syntax-decorations`、`document-highlights` 和 `hover` 的括号配对必须基于宿主提供的语法快照，不要退化为对原始文本的猜测。`inlay-hints` 当前使用文本扫描是已知例外，相关行为变更需同步测试和文档中的限制说明。
- 所有位置和范围遵循 OpenIDEA 约定：行号从 0 开始，列号按 UTF-16 计算。涉及偏移转换时优先使用 `openidea_plugin::text::{offset, position}`，并覆盖多字节字符测试。
- 修改设置时，同步维护设置读取与默认/回退逻辑、`settings.schema.json`、中文文案和测试。未知或缺失设置应回退到默认值。
- 功能、权限、兼容性版本或已知限制发生变化时，同步更新 `README.md`、`OVERVIEW.md`、`OVERVIEW.zh-CN.md` 中受影响的说明。
- 插件功能代码不要直接修改 `vendor/openidea-plugin/`。只有计划升级 SDK 时才从对应的官方发布 tag 整体替换，并验证构建与 API 兼容性。

## 构建与验证

准备 Rust 稳定版工具链和 `wasm32-wasip2` 目标。Windows 没有 MSVC 链接器时，可使用 `stable-x86_64-pc-windows-gnu` 工具链或设置 `CARGO_TOOLCHAIN`。

常用验证命令：

```powershell
# 仅运行测试
cargo test

# 运行测试、构建 release Wasm，并复制到 dist/plugin.wasm
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/build.ps1
```

Linux/macOS 使用 `bash scripts/build.sh`。

- 修改配对、着色、设置解析或位置计算逻辑时，在 `src/lib.rs` 的测试模块中补充或更新单元测试。
- 修改清单或打包相关文件后，检查 `scripts/discover_digest_files` 是否覆盖新增的随包资源。
- 发布前在具备签名私钥的环境中运行 `python scripts/package.py` 和 `python scripts/verify.py`，确认签名、digest、许可证声明和包内文件均通过检查。

## 发布约定

- 发布版本号在 `Cargo.toml` 和 `plugin.toml` 中保持一致。
- 在 `CHANGELOG.md` 和 `CHANGELOG.zh-CN.md` 顶部为当前版本添加 `## <version>` 小节；发布工作流会校验版本号和非空说明。
- 签名私钥、访问令牌等敏感信息只能通过环境变量、GitHub Secrets 或仓库外文件提供，绝不能提交到仓库或写入日志。
- 跨机器发布、市场登记和自动发布流程以 `PUBLISHING.md` 为准。
