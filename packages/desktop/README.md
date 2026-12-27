# IMOY Desktop

桌面应用基于 OpenCode v2.6.7 的 Rust 和 Rune 源码。启动和构建命令见[仓库说明](../../README.md)。本地构建使用随附的 IMOY CLI，源码开发使用本仓库的 [CLI](../cli)。默认关闭上游产品自动升级。

## 开发入口

- [桌面主程序](apps/desktop/src)管理窗口、会话和本地服务。
- [内置插件](plugins)使用 Psychoscript JavaScript。[插件开发指南](crates/opencode-plugin-spec/docs/writing-a-plugin.md)介绍可用接口。
- [功能模块](features)和[共享库](crates)由桌面端和 [WebGPU 入口](apps/web)复用。
- [主题与设计资源](../design)由产品独立维护。在仓库根目录运行 `.\bun.ps1 run design:build` 可重新生成桌面使用的 `theme.json` 和 `themes.json`。
- [IM 图标](../design/brand/imoy.svg)和[小尺寸字形](../design/brand/imoy-small.svg)共用一套构建流程。在仓库根目录运行 `.\bun.ps1 run icons:build` 可更新桌面和 Web 应用图标。
- [架构参考](ARCHITECTURE.md)保留上游模块名称和目录说明。上游文档和注释中的 packages/ui 路径指向 OpenCode 源仓库。

在仓库根目录运行 `.\bun.ps1 run dev:desktop --plugin-hot` 可调试插件。直接执行 Cargo 命令时先切换到 `packages/desktop`，确保加载这里的工具链和构建配置。

使用 `.\bun.ps1 run build:desktop` 生成的调试包会嵌入内置插件。如果构建时的源码目录仍可用，调试版优先读取其中的插件，便于迭代。上游的安装、签名和发布脚本保留作参考，当前产品从仓库根目录构建。

## Windows 内置浏览器

首次构建会下载并校验 CEF 运行库，编译浏览器进程，再把引擎放到 `dist/IMOY/OpenCode Browser Engine`。分发时请保留整个 `dist/IMOY` 目录。`dev:desktop` 也会复用该引擎。临时跳过引擎打包可设置 `IMOY_BUNDLE_BROWSER_ENGINE=0`。

在「设置 → 常规 → 启用内置浏览器引擎」中可随时切换。默认开启，关闭后停止引擎并暂停下载。Windows 调试版默认不访问本地下载服务。
