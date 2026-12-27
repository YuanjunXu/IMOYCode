# IMOY 桌面插件

桌面使用 Rune 和 Psychoscript，插件由 `plugin.toml` 和入口源码组成。当前宿主契约为 `1.23`，见[类型声明](../../../packages/desktop/plugins/opencode.d.ts)和[接口参考](../../../packages/desktop/crates/opencode-plugin-spec/docs/api.md)。

<a id="package"></a>

## 目录与加载

先看内置的 [BTW 插件清单](../../../packages/desktop/plugins/btw/plugin.toml)和[窗口入口](../../../packages/desktop/plugins/btw/init.js)。清单中 `entry` 指定窗口入口，`app` 可指定应用入口。通过 npm 包提供 GUI 部分时，导出 `./gui-experimental` 并指向该目录的 `plugin.toml`。

1. 对照[编写指南](../../../packages/desktop/crates/opencode-plugin-spec/docs/writing-a-plugin.md)定义所需的面板、命令、服务和权限。
2. 在仓库根目录执行 `.\bun.ps1 run client:generate`。生成的 `dist/maintenance/plugin/gui-experimental/` 包含本仓库桌面类型、清单格式和 TypeScript 配置。
3. 在仓库根目录执行 `.\bun.ps1 run dev:desktop --plugin-hot` 调试内置插件。加载方式见[桌面说明](../../../packages/desktop/README.md)。

## 上游版本差异

同一标签下的[英文 Rune 指南](rune.md)使用契约 1.22 示例。[中文旧版指南](legacy-electron.md)仍介绍 Electron、`@opencode/plugin/gui` 与 `.cjs`。这些旧示例只用于迁移参考。当前接口以本仓库的[契约定义](../../../packages/desktop/crates/opencode-plugin-spec/contract.json)和桌面源码为准。
