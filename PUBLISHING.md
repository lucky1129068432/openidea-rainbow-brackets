# 跨机器打包、签名与发布到 OpenIDEA 插件市场

本文档说明换一台电脑后如何恢复发布能力，以及以后发布新版本的步骤。打包与验签脚本已经放在 `scripts/` 中，不需要依赖临时电脑上的脚本。

## 需要长期保管的东西

1. **源码仓库**：<https://github.com/lucky1129068432/openidea-rainbow-brackets>（公开仓库，MIT）。
2. **发布者私钥**：当前机器上是 `D:\deepseek\lucky.key`，内容是一个 base64 编码的 32 字节 Ed25519 种子。
   - 这是发布者身份的唯一凭证，**不要提交到 Git、不要贴到聊天/Issue/PR**；`.gitignore` 已忽略 `*.key`。
   - 请把它备份到密码管理器或加密存储中；如果丢失，只能更换 publisher key、重新走市场登记。
   - 对应的公开密钥是 `oSepTjePsp7Yb3PrKFY1O4FpsYQfxFeVVxMPwy8g2bg=`，已经登记在 `publishers/lucky.toml`，`scripts/package.py` 也会校验私钥推导出的公钥必须与之相等。
3. **GitHub 账号凭据**：账号 `lucky1129068432` 的登录信息（推荐用 `gh auth login`，或设置具有 `repo` 权限的 `GITHUB_TOKEN` / `GitHub_Token`）。用来创建 Release、更新 `openidea-plugins` fork 并提交市场登记 PR。
4. **市场 fork**：<https://github.com/lucky1129068432/openidea-plugins>，以及上游仓库 `l0ng-ai/openidea-plugins`。

## 新电脑首次准备

### 1. 克隆项目

```powershell
git clone https://github.com/lucky1129068432/openidea-rainbow-brackets.git
cd openidea-rainbow-brackets
```

OpenIDEA 的 Rust SDK 已随仓库放在 `vendor/openidea-plugin`，不需要另外克隆 OpenIDEA 仓库。

### 2. 安装 Rust 和 wasm 目标

```powershell
rustup target add wasm32-wasip2
# Windows 上没有 MSVC Build Tools 时，用 GNU 工具链：
rustup toolchain install stable-x86_64-pc-windows-gnu --profile minimal
rustup target add wasm32-wasip2 --toolchain stable-x86_64-pc-windows-gnu
```

Linux/macOS 一般只需 `rustup target add wasm32-wasip2`。

### 3. 安装 Python 依赖

需要 Python 3.11+，在项目根目录执行：

```powershell
python -m pip install -r scripts/requirements.txt
```

### 4. 恢复签名私钥

把备份的 `lucky.key` 放到项目目录之外，例如 `%USERPROFILE%\.openidea\lucky.key`，然后任选一种方式：

```powershell
# 方式 A：使用默认位置 ~/.openidea/lucky.key
# 方式 B：显式指定位置
$env:OPENIDEA_KEY_FILE = "D:\secure\lucky.key"
# 方式 C：只在当前会话设置（也可以用于 CI secret）
$env:OPENIDEA_KEY_B64 = "<base64 编码的 32 字节 seed>"
```

### 5. 登录 GitHub

```powershell
gh auth login
```

或者设置环境变量 `$env:GITHUB_TOKEN`（或 `$env:GitHub_Token`），token 需要能读写 `lucky1129068432` 的仓库，并能向 `openidea-plugins` 提交 PR（classic PAT 的 `repo` scope 即可）。不要把 token 写进仓库。

## 日常打包和验签

在项目根目录执行：

```powershell
# Windows
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\build.ps1
python scripts/package.py
python scripts/verify.py
```

Linux/macOS：

```bash
bash scripts/build.sh
python3 scripts/package.py
python3 scripts/verify.py
```

`scripts/package.py` 会读取 `plugin.toml`，按官方规则计算 digest、用 `lucky.key` 签名并生成：

```
dist/lucky.rainbow-brackets-<version>.oiplugin
```

输出中会打印 `digest`、`sha256`、文件大小和公钥。`scripts/verify.py` 会解包归档，重新计算 digest、用登记公钥验签，并检查 `LICENSE` 中包含 MIT、Apache-2.0 和 OpenIDEA 归属声明。

注意：归档里 `SIGNATURE.json` 的 ZIP 时间戳会让每次重新打包出的 `.oiplugin` 文件拥有不同的 `sha256`，即使内容完全一致。发布时请使用本次运行 `scripts/package.py` 输出的 `sha256`，并把同一个 `.oiplugin` 文件上传到 Release；`verify.py` 校验的是包内容 digest 和签名，不受 ZIP 时间戳影响。如果以后在插件清单里新增了图标、设置 schema 等随包资源，需要同步更新 `scripts/package.py` 的 `discover_digest_files()`。

## 新版功能展示（What's New）

插件详情页的 **What's New** 内容来自清单字段 `change-notes` / `change-notes-file`。本仓库使用：

- `plugin.toml` 中 `change-notes-file = "CHANGELOG.md"`；
- `CHANGELOG.md`：英文版更新说明；
- `CHANGELOG.zh-CN.md`：中文版更新说明（清单引用的 Markdown 文件支持 `.<locale>.md` 本地化版本，中文界面显示中文版）。

每次发布新版本时，在 `CHANGELOG.md` 和 `CHANGELOG.zh-CN.md` 的标题下方（最新版本放最上面）新增一个小节，标题必须是 `## <version>`（例如 `## 0.1.1`），下面用 Markdown 写清新功能。`scripts/package.py` 会把这两个文件打进 `.oiplugin` 包并纳入 digest，市场索引会读取为插件详情里的 **What's New**；发布工作流还会检查当前版本小节是否存在，并把英文小节写入 GitHub Release 说明。注意标题必须与 `plugin.toml` 的 `version` 完全一致。

## GitHub Actions 一键发布（推荐）

仓库已配置 `.github/workflows/publish.yml`。以后在任何电脑（甚至手机）登录 GitHub，打开仓库的 **Actions → Publish to OpenIDEA Marketplace → Run workflow** 即可：

- `version`：留空则读取 `plugin.toml` 的版本；填写时必须与 `plugin.toml` 一致；
- `overwrite`：是否允许覆盖同版本的 Release 附件和登记条目（默认关闭；已合并发布的版本请改版本号，不要覆盖）；
- `dry_run`：只构建、打包签名和验签，不创建 Release 或 PR，适合先试跑。

工作流使用仓库的两个 Secret（Settings → Secrets and variables → Actions）：

- `OPENIDEA_KEY_B64`：签名私钥 `lucky.key` 文件里的 base64 内容；
- `REGISTRY_TOKEN`：能更新 fork `lucky1129068432/openidea-plugins` 并向 `l0ng-ai/openidea-plugins` 提交 PR 的 GitHub Token（classic PAT 需要 `repo` scope）。

本仓库已经配置好这两个 Secret；如果以后更换密钥/Token，到仓库设置里更新即可。工作流会执行：单元测试 + 构建 wasm → 检查 `CHANGELOG*.md` 是否有当前版本小节 → `scripts/package.py` 签名 → `scripts/verify.py` 验签 → 创建/更新 GitHub Release 并上传 `.oiplugin`（Release 说明使用 `CHANGELOG.md` 当前版本小节）→ `scripts/update_registry.py` 把 fork 分支 `registry/lucky.rainbow-brackets-v<version>` 重置到 upstream `main`，追加新版本条目并创建或更新向 `l0ng-ai/openidea-plugins` 提交的 PR。

## 手动发布新版本（本地命令）

1. 修改 `plugin.toml` 的 `version`（建议同时同步 `Cargo.toml` 的 `version`），在 `CHANGELOG.md` 和 `CHANGELOG.zh-CN.md` 顶部写好 `## <version>` 新功能说明，更新文档和 `LICENSE`（如果新增第三方组件）。
2. 运行 `scripts/build.ps1`（或 `build.sh`），再运行 `scripts/package.py` 和 `scripts/verify.py`。
3. 创建 GitHub Release 并上传安装包：
   - 网页方式：在项目仓库创建 tag `v<version>` 和 Release，把 `dist/lucky.rainbow-brackets-<version>.oiplugin` 作为附件上传。
   - 或使用 GitHub CLI：

     ```powershell
     gh release create v<version> dist/lucky.rainbow-brackets-<version>.oiplugin `
       --title "v<version>" --notes "Release notes..."
     ```

4. 更新市场登记仓库：
   - 在 `lucky1129068432/openidea-plugins` 从上游 `main` 建一个新分支；
   - `publishers/lucky.toml` 已经存在，通常不需要改；
   - 在 `plugins/lucky.rainbow-brackets.toml` 的 `[[versions]]` 下**追加**新版本条目（不要改已经发布的旧版本）：

     ```toml
     [[versions]]
     version = "<version>"
     package = "https://github.com/lucky1129068432/openidea-rainbow-brackets/releases/download/v<version>/lucky.rainbow-brackets-<version>.oiplugin"
     sha256 = "<package.py 输出的 sha256>"
     ```

   - 从 fork 分支向 `l0ng-ai/openidea-plugins:main` 提交 PR，等待自动 CI 和维护者审核。

> 如果某个版本尚未被市场接受合并，需要修复包内容（例如修正许可证），可以替换该版本 Release 的附件，并更新登记文件中的 `sha256`；如果版本已经被合并/发布，则应该升级版本号，不要覆盖已发布版本。

## 安全提醒

- 私钥、token 只保存在密码管理器、本机凭据或 CI Secret 中，不进入 Git 历史。
- 发布后建议在另一台电脑上用 `git clone` 和上述流程试跑一次，确认没有遗漏本机环境。
- GitHub Actions 一键发布已经配置：签名私钥保存在 Actions Secret `OPENIDEA_KEY_B64`，市场登记使用的 token 保存在 `REGISTRY_TOKEN`。拥有仓库写权限的人都可以触发该工作流，请保护好 GitHub 账号并开启 2FA；如果怀疑密钥或 token 泄露，立即更换 publisher key/登记信息并更新对应 Secret。
