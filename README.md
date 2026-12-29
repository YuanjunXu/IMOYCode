# IMOY

艾默，懂你的助手。

IMOY 基于本机 OpenCode 仓库的 `v2.6.7` 开发。产品版本为 `0.1.0`，引擎独立升级。日常开发和构建直接使用本仓库的源码。查看上游变化和更新引擎需要上游 Git 仓库。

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

可在 [dist 目录](dist/) 下载 Windows x64 安装包。安装包由 Git LFS 管理，克隆仓库后可运行 `git lfs pull --include="dist/IMOY-*-windows-x64-setup.exe"` 获取完整文件。

在 Windows x64 上运行 `.\bun.ps1 run package:win64`，生成 `dist/IMOY-<版本>-windows-x64-setup.exe`。安装包使用本项目的 CLI，默认包含 CEF 浏览器引擎。此命令不签名，也不单独发布 CLI 或 Web 端。

安装程序仅为当前用户安装。点击「更改目录」可选择空文件夹。选中已有其他文件的父目录时，安装程序会在其中使用 `IMOY` 子目录，安装前会显示最终路径。

安装后，在 IMOY「设置 → 偏好设置 → 常规」中打开「开机自动启动」，下次登录 Windows 时就会自动打开 IMOY。此选项默认关闭，仅对当前用户生效。关闭开关或卸载应用会移除该安装版本的启动项。如果在任务管理器中禁用了启动项，可在 Windows「设置 → 应用 → 启动」中重新启用 IMOY。

在 Windows「设置 → 应用 → 已安装的应用」中卸载 IMOY，默认保留数据。检测到独立 CLI、Web 端、其他桌面版本或独立服务时，卸载窗口会提示并隐藏清除选项。否则可勾选「同时清除数据目录」，删除默认目录中由 IMOY 管理的会话、配置、缓存及当前桌面版本的数据，保留项目文件和外部自定义目录。

卸载程序会检查系统安装记录、命令搜索路径、常用安装目录和本地服务。独立 CLI 和本地 Web 服务启动时也会在 `~/.imoy/state/clients/` 记录入口路径。入口移除后，记录不再阻止清理。桌面端随附的 CLI 不计为独立安装。放在其他位置、未登记且从未运行过的便携版可能无法识别，仍需共享数据时请保留默认选项。

## 开发边界

| 目录 | 职责 |
| --- | --- |
| [engine/packages](engine/packages) | 固定版本的 SDK、Core、Server、Client、协议与运行依赖，范围见[上游清单](engine/upstream.json) |
| [engine/packages/process-daemon](engine/packages/process-daemon) | Rust 持久化终端服务源码，随引擎校验和更新 |
| [engine/src](engine/src) | IMOY 维护的适配层，提供嵌入式 SDK、服务入口和数据库路径等共用逻辑 |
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

## 配置与数据

默认本地服务监听 `127.0.0.1:29151`。运行 `.\dist\IMOY\imoy-cli.exe debug paths` 可查看生效路径。

| 内容 | 默认位置 |
| --- | --- |
| 本地渠道会话数据库 | `~/.imoy/data/imoy-local.db` |
| 桌面端默认项目 | `~/.imoy/project/` |
| 服务注册文件 | `~/.imoy/state/service-local.json` |
| 全局配置 | `~/.imoy/config/imoy.json` 或 `imoy.jsonc` |
| 缓存、工具、日志和临时文件 | `~/.imoy/` 下的 `cache/`、`bin/`、`logs/`、`tmp/` |
| 桌面端窗口、选项和草稿 | `~/.imoy/desktop/`，调试版和发布版分开保存 |

桌面端自动创建默认项目并始终保留。其他本机目录只有在用户主动添加后才会列为项目。关闭项目后，对话仍可在「最近」中访问，重新打开同一目录即可恢复项目下的对话列表。

项目配置可放在项目根目录或 `.imoy/` 下，文件名为 `imoy.json` 或 `imoy.jsonc`。旧目录与配置不会自动迁移。

使用 `IMOY_HOME` 修改根目录，或用 `IMOY_DATA_DIR`、`IMOY_CONFIG_DIR`、`IMOY_STATE_DIR`、`IMOY_CACHE_DIR` 分别指定目录。单项目录优先于 `IMOY_HOME`。未设置这两项时，显式设置的 `XDG_*_HOME` 仍会在对应目录下使用 `imoy/`。相对路径的 `IMOY_DB` 以数据目录为基准。

产品环境变量使用 `IMOY_*`。服务商的密钥名、协议字段和 `@opencode/*` 包名沿用上游约定。CLI 更新地址暂时留空，不自动检查或安装更新。连接 WSL 和 SSH 主机需在目标环境预装 `imoy`。

## 编辑器扩展

在仓库根目录运行 `.\bun.ps1 run package:vscode`，首次打包会获取指定版本的 VSCE。使用 VS Code 的“从 VSIX 安装”选取 `extensions/vscode/dist/` 下的安装包。扩展标识为 `imoy.imoy-vscode`。在用户设置中将 `imoy.executablePath` 指向本机 `dist\IMOY\imoy-cli.exe` 的绝对路径，或使用 PATH 中的 `imoy`。操作说明见[扩展文档](extensions/vscode/README.md)。

## 持久化终端

默认构建继续使用 Core 指定的 `@opencode/pty` 预编译程序。开发守护进程时，按[模块说明](engine/packages/process-daemon/README.md)准备 Rust 1.90.0 和 Zig 0.16.0，在 `engine/packages/process-daemon` 目录执行 `cargo build --locked`。回到根目录后，可在当前 PowerShell 会话中指定本机编译的程序。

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
| 离线比较指定版本，升级后也能回看 | `.\bun.ps1 run upstream:diff v2.6.7 --from v2.6.6` |

默认从[引擎清单](engine/upstream.json)锁定的提交开始比较。`upstream:check` 从上游仓库的 `origin` 获取所需标签或 `origin/dev`，不切换分支。两条命令都支持指定目标标签和 `--from`。离线预览优先读 `origin/dev`，缺少时读本地 `dev`。两端提交相同时只输出提示。

有差异时，在 `dist/upstream/` 打开对应的 Markdown 报告。先看「需要人工检查」和「引擎与定制端同时变更」，再看发布亮点、模块、接口、实验开关、模型目录和依赖。配套 JSON 保留文件状态、非合并提交、模型 ID 增删及引用位置。同一版本组合再次检查会刷新报告，开发分支报告按目标提交区分。

新功能取自上游 `CHANGELOG.md` 和标为 `feat`、`feature` 的提交。提交可能被后续改动撤回。脚本按变更前的接口路径、操作 ID 及移除的实验开关名查找本地引用，动态拼接的调用需要人工核对。报告不修改源码，也不会推进引擎版本。

## 更新引擎

从报告选定正式标签后先执行预演。`dev` 仅供预览。上游仓库需要同时具备当前提交和目标标签。

```powershell
.\bun.ps1 run engine:check
$tag = Read-Host '输入目标 OpenCode 标签，例如 v2.6.7'
.\bun.ps1 run engine:update $tag --dry-run
```

预演只打印差异摘要并检查补丁能否应用。正式更新在应用补丁前自动保存完整报告，核对目标版本及依赖变化后再执行。

```powershell
.\bun.ps1 run engine:update $tag
.\bun.ps1 install
.\bun.ps1 run typecheck
.\bun.ps1 run engine:smoke
.\bun.ps1 run build:desktop
```

同步范围限于清单列出的引擎包、`engine/LICENSE` 和版本清单。`engine/packages/util/src/global.ts` 的原有补丁值仍为 `imoycode`。IMOY 在源码启动和构建时通过 [产品适配层](packages/product/loader.ts) 统一标识，不改写引擎文件。仓库外直接使用源码 SDK 时，先预加载 [preload.ts](packages/product/preload.ts)。校验发现额外改动时会停止。遇到上游新增工作区依赖、根目录依赖版本表或补丁变化，需要单独核对 `package.json`、`patches/` 与 `bun.lock`。产品代码和适配层由本仓库独立维护。

上游版权及许可见 [LICENSE](LICENSE) 和 [engine/LICENSE](engine/LICENSE)。
