# IMOY

艾默，懂你的助手。

[![CI](https://github.com/YuanjunXu/IMOYCode/actions/workflows/ci.yml/badge.svg?branch=dev)](https://github.com/YuanjunXu/IMOYCode/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

IMOY 提供 Windows 桌面端、命令行和终端界面。你可以在桌面端打开本地项目，配置模型服务，也可以通过 [VS Code 扩展](extensions/vscode/README.md)在编辑器中打开 CLI。

[下载安装](#windows-x64-安装与卸载) · [使用和开发资料](docs/README.md) · [更新记录](CHANGELOG.md) · [报告问题或建议功能](https://github.com/YuanjunXu/IMOYCode/issues/new/choose) · [参与开发](CONTRIBUTING.md) · [私密报告安全问题](SECURITY.md)

## 版本和分支

- **使用 IMOY**：在 [GitHub Releases](https://github.com/YuanjunXu/IMOYCode/releases) 查看正式版。若尚无正式版，可手动安装 [dist/](dist/) 中的本地构建包。此包不参与自动更新。
- **参与开发**：默认分支 `dev` 用于日常开发，`main` 用于稳定版本。请从 `dev` 创建分支并向 `dev` 提交 PR。详见[贡献指南](CONTRIBUTING.md)和[开发计划](ROADMAP.md)。
- **引擎与许可**　IMOY 基于 [OpenCode v2.7.0](https://github.com/anomalyco/opencode/tree/0bca64a044e2313bc4120aabb9b7eef995dcee1c) 开发，产品版本为 `0.1.0`，引擎独立升级。IMOY 代码采用 [MIT 许可](LICENSE)，保留[上游许可与版权声明](engine/LICENSE)。第三方资源遵循各自的许可。

日常开发和构建直接使用本仓库的源码。查看上游变化和更新引擎需要上游 Git 仓库。

## Windows 开发

在仓库根目录使用 PowerShell。准备 Git、Node.js 和 npm。启动脚本 `bun.ps1` 首次运行时会将 Bun 1.4.4 安装到本地 `.cache/`。已有相同版本的 Bun 时，可以直接使用 `bun`。

```powershell
.\bun.ps1 install --frozen-lockfile
.\bun.ps1 run dev --version
.\bun.ps1 run dev
```

最后一条命令打开终端界面。桌面开发还需要 rustup、Visual Studio C++ 构建工具和 Windows SDK。[Rust 工具链](packages/desktop/rust-toolchain.toml)固定为 1.99.1，首次编译会获取 Rune 等依赖。

| 操作 | 根目录命令 |
| --- | --- |
| 从源码启动桌面，使用本仓库 CLI | `.\bun.ps1 run dev:desktop` |
| 构建本机 CLI 和桌面调试包 | `.\bun.ps1 run build:desktop` |
| 制作 Windows x64 桌面安装包 | `.\bun.ps1 run package:win64` |
| 构建 VS Code 扩展 | `.\bun.ps1 run build:vscode` |
| 打包可安装的 VSIX | `.\bun.ps1 run package:vscode` |
| 运行已构建的桌面程序 | `.\dist\IMOY\IMOY.exe` |
| 查看本地服务状态 | `.\dist\IMOY\imoy-cli.exe service status` |
| 停止本地服务 | `.\dist\IMOY\imoy-cli.exe service stop` |
| 从本仓库生成桌面主题、主题色样和图标索引 | `.\bun.ps1 run design:build` |
| 只读核对主题、[界面配色一致性](packages/design/README.md#配色一致性检查案例)和图标索引 | `.\bun.ps1 run design:check` |
| 核对内置模型目录及客户端生成结果 | `.\bun.ps1 run catalog:sync --check`、`.\bun.ps1 run client:generate --check` |
| 检查 OpenTUI 版本和 MCP 补丁 | `.\bun.ps1 run upgrade:opentui --check`、`.\bun.ps1 run upgrade:mcp --check` |
| 检查引擎适配层与构建脚本类型 | `.\bun.ps1 run typecheck` |
| 检查 SDK 和源码 CLI 的会话读写 | `.\bun.ps1 run engine:smoke` |
| 对随包 CLI 做同一检查 | `.\bun.ps1 run engine:smoke dist/IMOY/imoy-cli.exe` |

使用调试包时请保留 `dist/IMOY/` 内的桌面程序、CLI、版本文件和许可文件。实际对话需要在 IMOY 内配置模型服务。联调脚本在临时目录中创建会话，无需模型密钥。

### Windows x64 安装与卸载

[dist 目录](dist/) 中的 Windows x64 本地安装包由 Git LFS 管理，克隆仓库后可运行 `git lfs pull --include="dist/IMOY-*-windows-x64-setup.exe"` 获取完整文件。

在 Windows x64 上运行 `.\bun.ps1 run package:win64`，生成 `dist/IMOY-<版本>-windows-x64-setup.exe`。安装包使用本项目的 CLI，默认包含 CEF 浏览器引擎。首次构建需要联网获取[持久化终端](#持久化终端)的编译依赖。此命令不签名，也不单独发布 CLI 或 Web 端。

安装程序仅为当前用户安装。点击「更改目录」可选择空文件夹。选中已有其他文件的父目录时，安装程序会在其中使用 `IMOY` 子目录，安装前会显示最终路径。

安装后，在 IMOY「设置 → 偏好设置 → 常规」中打开「开机自动启动」，下次登录 Windows 时就会自动打开 IMOY。此选项默认关闭，仅对当前用户生效。关闭开关或卸载应用会移除该安装版本的启动项。如果在任务管理器中禁用了启动项，可在 Windows「设置 → 应用 → 启动」中重新启用 IMOY。

双击安装目录中与 `IMOY.exe` 同级的 `Uninstall.exe`，或在 Windows「设置 → 应用 → 已安装的应用」中选择卸载 IMOY。两种方式都会打开卸载确认窗口。如果旧版安装目录中没有 `Uninstall.exe`，也可以在该目录的 PowerShell 中运行 `.\IMOY.exe --uninstall`。

卸载默认保留数据。检测到独立 CLI、Web 端、其他桌面版本或独立服务时，卸载窗口会提示并隐藏清除选项。否则可勾选「同时清除数据目录」，删除默认目录中由 IMOY 管理的会话、配置、缓存及当前桌面版本的数据，保留项目文件和外部自定义目录。

卸载程序会检查系统安装记录、命令搜索路径、常用安装目录和本地服务。独立 CLI 和本地 Web 服务启动时也会在 `~/.imoy/state/clients/` 记录入口路径。入口移除后，记录不再阻止清理。桌面端随附的 CLI 不计为独立安装。放在其他位置、未登记且从未运行过的便携版可能无法识别，仍需共享数据时请保留默认选项。

### Windows 桌面自动更新

Windows 正式版默认在启动约 10 秒后从 [GitHub Releases](https://github.com/YuanjunXu/IMOYCode/releases/latest) 检查最新正式版，此后每 10 分钟检查一次。发现更高版本后，IMOY 会在后台下载并校验更新，正常退出时自动安装。也可以按提示立即重启安装。

在「设置 → 偏好设置 → 常规」可手动检查更新，或分别关闭「自动检查更新」和「退出时安装更新」。已保存的选择会保留。已发布的 `v0.1.0` 默认仅自动检查和下载，可在同一位置开启「退出时安装更新」。设置环境变量 `IMOY_DISABLE_AUTOUPDATE=1` 可禁用更新器。

旧版 `local` 安装包没有接入更新源，首次切换请手动安装正式版。请先退出旧版，保留数据，使用正式版安装程序选择的目录。部分早期本地包与正式版共用 Windows 卸载记录。新版 `package:win64` 使用独立的卸载记录和 `IMOY (Local)` 快捷方式，与正式版并存时请选择不同的安装目录。调试包、未注册的解压目录和本地 `package:win64` 包不参与正式版更新。

**从本地安装包迁移桌面偏好**

同一渠道重装会继续使用保留的桌面数据库。本地版和正式版分开保存桌面状态。新版 Windows 正式版首次建库时会从本地版导入本机项目、置顶会话、模型选择和偏好。两边后续各自保存。远程连接、授权、窗口、草稿和待发送消息不跨渠道导入。

已经启动过正式版的用户，可在有 Rust 构建环境的 Windows 上从仓库根目录运行以下命令预览合并内容。

```powershell
Set-Location packages/desktop
cargo run --locked -p opencode-storage --bin imoy-restore
```

完全退出两个版本（包括托盘）后，在同一目录运行 `cargo run --locked -p opencode-storage --bin imoy-restore -- --apply`。工具会先将正式版数据库和未合并的写入日志备份到正式版数据目录下的 `before-import-<时间戳>/`。默认保留正式版已有的值。要优先恢复本地版的偏好设置，可使用 `-- --prefer-local-settings` 预览，再用 `-- --prefer-local-settings --apply` 写入。两种方式都会保留正式版已有的会话模型选择和置顶顺序。

**首次配置发布**

1. 发布仓库 `YuanjunXu/IMOYCode` 的 Releases 需要允许匿名下载。维护者在 Windows 上准备 PowerShell 7、Node.js 和已登录、有仓库管理权限的 GitHub CLI。
2. 运行 `pwsh -NoProfile -File script/release/setup-key.ps1 -ConfigureGitHub`。脚本为当前 Windows 账户生成 Ed25519 密钥，将私钥用 DPAPI 加密保存在 `%LOCALAPPDATA%\IMOYCode\release\windows-ed25519.dpapi`，将公钥写入仓库变量 `IMOY_UPDATE_PUBLIC_KEY`，将私钥写入 Actions Secret `IMOY_UPDATE_PRIVATE_KEY`。重复运行不会替换已有的签名密钥。不要把私钥写入代码、日志或聊天。请妥善备份签名密钥，DPAPI 文件依赖原 Windows 账户的密钥材料。
3. 限制 `v*` 标签创建权限，保护发布工作流和签名脚本。正式版内置构建时的公钥，直接更换密钥会让旧客户端拒绝新包。

**发布新版**

- 在根 `package.json` 中更新产品版本，采用 `主版本.次版本.修订号`。确认对应提交后推送同版本的 `v` 标签，例如版本 `0.1.1` 对应 `v0.1.1`。普通分支推送不会发布。
- [发布工作流](.github/workflows/release.yml) 在 Windows x64 上构建安装程序与内嵌的同一份 `.tar.zst`。独立的发布任务生成 `latest.json` 和 `SHA256SUMS`，附件上传完成后才将草稿设为最新正式版。上传中断时先检查同标签草稿，再决定是否清理并重试。
- 更新器只接受更高版本，校验 Ed25519 签名、发布序号、文件长度和 SHA-256。首次安装的 `.exe` 没有 Windows Authenticode 签名，Windows 可能显示未知发布者。可用 `Get-FileHash -Algorithm SHA256` 核对下载文件与 `SHA256SUMS`。
- 发布使用标签中已提交的 `engine/` 和锁文件，随桌面包分发本仓库构建的 CLI。工作流不会拉取或升级 OpenCode 上游引擎。引擎升级仍由维护者单独决定。

## 开发边界

| 目录 | 职责 |
| --- | --- |
| [engine/packages](engine/packages) | 固定版本的 SDK、Core、Server、Client、协议与运行依赖，范围见[上游清单](engine/upstream.json) |
| [engine/packages/process-daemon](engine/packages/process-daemon) | Rust 持久化终端服务源码，随引擎校验和更新 |
| [engine/src](engine/src) | IMOY 引擎适配层，提供嵌入式 SDK、服务入口、数据库路径和实验开关读写 |
| [engine/patches](engine/patches) | 需要由引擎执行或修复的行为，按功能单独维护 |
| [packages/product](packages/product) | 开发和打包共用的目录、环境变量及提示词适配 |
| [packages/cli](packages/cli) | Bun 和 TypeScript 命令行、服务进程管理、端口和配置 |
| [packages/tui](packages/tui) | OpenTUI 和 Solid 终端界面 |
| [packages/desktop](packages/desktop) | Rust 和 Rune 原生桌面，以及共用桌面代码的 WebGPU 入口 |
| [packages/design](packages/design) | 产品维护的主题、设计变量、图标、字体、动效和[交互逻辑](packages/design/interactions)，独立于引擎更新 |
| [packages/shared](packages/shared) | theme 主题解析、latex 公式和 merman 图表渲染 |
| [packages/plugins](packages/plugins) | 可选服务端插件，独立安装，默认不加载 |
| [packages/desktop/plugins](packages/desktop/plugins) | 桌面程序内置插件 |
| [extensions/vscode](extensions/vscode) | 打开或切换 CLI 终端，插入文件或选中行的引用 |
| [docs](docs) | V2 架构记录、SDK、客户端与插件开发资料 |
| [script](script) | 启动、构建、引擎更新及验证命令，共用工具位于 [lib](script/lib) |
| [script/maintenance](script/maintenance) | 模型目录、API 生成与校验，OpenTUI 和 MCP SDK 升级 |
| [patches](patches) | Bun 安装时应用的第三方依赖补丁 |

桌面端自动启动或复用 IMOY CLI 提供的本地服务，终端使用同一个服务。CLI 通过 `@imoycode/engine/server` 接入引擎。需要在进程内直接调用 SDK 时使用 `openEngine()`，用完调用 `close()`。示例见[会话联调脚本](script/smoke.ts)。

新增功能先检查[上游插件接口](engine/packages/plugin/src/README.md)和现有 SDK。产品逻辑放在对应客户端、插件或 `packages/product/` 中。多端复用的引擎调用由 `engine/src/` 封装，例如 [updateFlags](engine/src/flag.ts) 在写入配置后重载服务。目录由 [paths.ts](packages/product/paths.ts) 解析，数据库文件名由 [database.ts](engine/src/database.ts) 确定。CLI 通过[服务注册信息](packages/cli/src/services/service-registration.ts)和上游版本回调校验产品版本与引擎标签。

## 配置与数据

默认本地服务监听 `127.0.0.1:29151`。运行 `.\dist\IMOY\imoy-cli.exe debug paths` 可查看生效路径。

| 内容 | 默认位置 |
| --- | --- |
| 本地渠道会话数据库 | `~/.imoy/data/imoy-local.db` |
| 桌面端默认项目 | `~/.imoy/project/` |
| 服务注册文件 | `~/.imoy/state/service-local.json` |
| 全局配置 | `~/.imoy/config/imoy.json` 或 `imoy.jsonc` |
| 缓存、工具、日志和临时文件 | `~/.imoy/` 下的 `cache/`、`bin/`、`logs/`、`tmp/` |
| 本地安装包的项目列表、偏好和草稿 | `~/.imoy/desktop/data/imoy-desktop/imoy.sqlite` |
| 正式版的项目列表、偏好和草稿 | `~/.imoy/desktop/data/imoy-desktop.stable/imoy.sqlite` |
| 调试版的项目列表、偏好和草稿 | `~/.imoy/desktop/data/imoy-desktop.debug/imoy.sqlite` |

桌面端自动创建默认项目并始终保留。其他本机目录只有在用户主动添加后才会列为项目。关闭项目后，对话仍可在「最近」中访问，重新打开同一目录即可恢复项目下的对话列表。

项目配置可放在项目根目录或 `.imoy/` 下，文件名为 `imoy.json` 或 `imoy.jsonc`。旧目录与配置不会自动迁移。

使用 `IMOY_HOME` 修改根目录，或用 `IMOY_DATA_DIR`、`IMOY_CONFIG_DIR`、`IMOY_STATE_DIR`、`IMOY_CACHE_DIR` 分别指定目录。单项目录优先于 `IMOY_HOME`。未设置这两项时，显式设置的 `XDG_*_HOME` 仍会在对应目录下使用 `imoy/`。相对路径的 `IMOY_DB` 以数据目录为基准。

产品环境变量使用 `IMOY_*`。服务商的密钥名、协议字段和 `@opencode/*` 包名沿用上游约定。CLI 更新地址暂时留空，不自动检查或安装更新。连接 WSL 和 SSH 主机需在目标环境预装 `imoy`。

### 实验功能

旁支对话和动态工具更新默认关闭，开发版也一样。`all_flags` 和 `IMOY_FLAGS=all` 不会打开这两项。可以在桌面端「设置 → 实验」或 TUI 开发工具栏的「Experiments」中分别切换。界面修改会保存到所连接服务的全局配置并重新加载服务。项目配置可以单独覆盖其中一项，显式指定的 `IMOY_FLAGS` 优先级最高。

也可以在全局或项目的 `imoy.json`、`imoy.jsonc` 中按需合并以下配置。只开启一项时只需写入对应的键。

```json
{
  "experimental": {
    "side_threads": true,
    "tool_updates": true
  }
}
```

**旁支对话**

- 在已有消息的会话中提交 `/btw 问题` 或 `/side 问题`，即可带着当前上下文单独追问。
- 单独提交 `/btw` 查看该会话的旁支历史。桌面端若第一次回车只补全了命令，再按一次回车即可。
- 旁支不能使用编辑工具，只能调用 `explore` 子代理，Shell 沿用会话权限。向主会话交接时，每次都需要确认。批准后，旁支中的用户提问与交接建议会一起排入主会话。
- 关闭功能后仍保留历史，重新开启即可查看。关闭期间或连接不支持旁支的旧服务时，`/btw 问题` 仍提供原来的一次性回答。

**动态工具更新**

支持的模型会在对话中接收工具列表变化，例如 MCP 工具的新增、替换或移除，尽量复用提示缓存。模型或协议不支持相应变化时，引擎会发送完整的可用工具列表。

## 编辑器扩展

在仓库根目录运行 `.\bun.ps1 run package:vscode`，首次打包会获取指定版本的 VSCE。使用 VS Code 的“从 VSIX 安装”选取 `extensions/vscode/dist/` 下的安装包。扩展标识为 `imoy.imoy-vscode`。在用户设置中将 `imoy.executablePath` 指向本机 `dist\IMOY\imoy-cli.exe` 的绝对路径，或使用 PATH 中的 `imoy`。操作说明见[扩展文档](extensions/vscode/README.md)。

## 持久化终端

`package:win64` 和 `release:win64` 默认从引擎源码构建持久终端，包含 Windows Ctrl+C 修复。单独验证时运行 `.\bun.ps1 run build:cli --source-pty`。构建使用[模块锁定的工具链](engine/packages/process-daemon/rust-toolchain.toml)和 Zig 0.16.0，首次编译会拉取固定版本的 Ghostty。缺少匹配的 Zig 或需要兼容 MSVC 14.52 时，脚本会下载并校验 Zig 或 MSVC 14.51 头文件，缓存到项目的 `.cache/pty-tools`，不修改系统安装。

日常开发和普通 `build:cli` 继续使用 Core 指定的 `@opencode/pty` 预编译程序。手动构建可按[模块说明](engine/packages/process-daemon/README.md)在 `engine/packages/process-daemon` 目录执行 `cargo build --locked`。回到根目录后，可在当前 PowerShell 会话中指定本机编译的程序。打包时指定 `IMOY_PTY_BIN` 或 `IMOY_SIGNED_HELPERS_DIR` 也会直接使用提供的文件。

```powershell
$env:IMOY_PTY_BIN = (Resolve-Path .\engine\packages\process-daemon\target\debug\opencode-pty.exe).Path
.\bun.ps1 run dev --standalone
Remove-Item Env:IMOY_PTY_BIN
```

`--standalone` 启动独立服务，避免复用已运行的后台服务。守护进程使用独立版本号，升级脚本会核对上游 Cargo、npm 和 Core 声明的版本。

## 查看 OpenCode 新增了什么

[对比脚本](script/upstream.ts)和[引擎更新脚本](script/engine.ts)共用相邻的 `../opencode` 仓库。也可以设置 `$env:IMOY_SOURCE` 指向其他 OpenCode Git 仓库。CLI、TUI 和 Desktop 由 IMOY 独立维护，所有命令都只把这三端的上游改动列为参考。

| 操作 | 根目录命令 |
| --- | --- |
| 联网检查最新正式版 | `.\bun.ps1 run upstream:check` |
| 联网预览开发分支 | `.\bun.ps1 run upstream:check dev` |
| 离线比较本地最高正式标签或开发分支 | `.\bun.ps1 run upstream:diff` 或 `.\bun.ps1 run upstream:diff dev` |
| 离线比较指定版本，升级后也能回看 | `.\bun.ps1 run upstream:diff v2.7.0 --from v2.6.7` |

默认从[引擎清单](engine/upstream.json)锁定的提交开始比较。`upstream:check` 从上游仓库的 `origin` 获取所需标签或 `origin/dev`，不切换分支。两条命令都支持指定目标标签和 `--from`。离线预览优先读 `origin/dev`，缺少时读本地 `dev`。两端提交相同时只输出提示。

有差异时，在 `dist/upstream/` 打开对应的 Markdown 报告。先看「需要人工检查」和「引擎与定制端同时变更」，再看发布亮点、模块、接口、实验开关、模型目录和依赖。配套 JSON 保留文件状态、非合并提交、模型 ID 增删及引用位置。同一版本组合再次检查会刷新报告，开发分支报告按目标提交区分。

新功能取自上游 `CHANGELOG.md` 和标为 `feat`、`feature` 的提交。提交可能被后续改动撤回。脚本按变更前的接口路径、操作 ID 及移除的实验开关名查找本地引用，动态拼接的调用需要人工核对。报告不修改源码，也不会推进引擎版本。

## 更新引擎

从报告选定正式标签后先执行预演。`dev` 仅供预览。上游仓库需要同时具备当前提交和目标标签。

```powershell
.\bun.ps1 run engine:check
$tag = Read-Host '输入目标 OpenCode 标签，例如 v2.7.0'
.\bun.ps1 run engine:update $tag --dry-run
```

预演在临时索引中试装目标版本的补丁，并检查 IMOY 数据目录和配置文件名的映射。预演不会改写源码或版本清单。正式更新在应用补丁前自动保存完整报告，核对目标版本及依赖变化后再执行。

```powershell
.\bun.ps1 run engine:update $tag
.\bun.ps1 install
.\bun.ps1 run typecheck
.\bun.ps1 run engine:smoke
.\bun.ps1 run build:desktop
```

同步范围限于清单列出的引擎包、`engine/LICENSE` 和版本清单。遇到上游新增工作区依赖、根目录依赖版本表或补丁变化，需要单独核对 `package.json`、`patches/` 与 `bun.lock`。在 Bun 中调用 `openEngine()` 会自动加载产品路径适配。若还需要提前导入其他 OpenCode 模块，请先预加载 [preload.ts](packages/product/preload.ts)。

### 维护引擎补丁

[引擎清单](engine/upstream.json) 中的 `digest` 对应未经修改的上游文件。`engine:check` 在临时 Git 索引中逆序撤销当前版本的[产品补丁](engine/patches)，再核对摘要。更新时先核对目标上游版本，再按目标清单顺序应用补丁。未登记的改动、缺失的补丁或冲突均会中止更新。

`patches` 列出默认补丁，`patchesByTag` 为指定版本提供完整的替代清单，空数组表示该版本无需补丁。例如 `v2.6.7` 仅使用该版本的实验配置补丁。若新版已吸收某项修复，可以先为旧版保留原清单，再从默认清单中移除该补丁。回退引擎源码时仍需核对旧版能否满足当前客户端的接口要求。

补丁路径以 `engine/` 为基准。优先读取 `engine/patches/<标签>/<名称>.patch`，缺少该版本的专用文件时使用 `engine/patches/<名称>.patch`。遇到上下文冲突时，保留当前版本的补丁，在目标版本目录中调整冲突项并重新预演。修改配置结构后运行 `client:generate --check` 核对生成客户端。

| 补丁 | 作用 |
| --- | --- |
| `experimental-config` | 复用服务端配置写入及重载机制，按配置契约允许写入或清除 `home_memory`、`mcp_apps`、`side_threads`、`tool_updates`。后两项须显式开启。 |
| `side-thread-policy` | 服务端按会话所在项目检查旁支开关，交接到主会话前逐次确认。 |
| `handoff-questions` | 按旁支起始消息截取用户提问，避免把同一毫秒内从主会话复制的消息重复交接。 |

上游版权及许可见 [LICENSE](LICENSE) 和 [engine/LICENSE](engine/LICENSE)。
