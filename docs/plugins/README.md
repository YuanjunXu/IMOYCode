# 构建插件

> 示例沿用上游命令、包名和配置。参阅 [IMOY 开发说明](../README.md)。 [OpenCode v2.6.7 原文](https://github.com/anomalyco/opencode/blob/e78283a2217c8c7501c5b45a4687ab1781f8e8c2/services/site/src/docs/content/zh/build/plugins/index.mdx)

插件可以修改 OpenCode 的行为并添加新功能。插件是一个包，包含服务器部分、TUI 部分、GUI 部分，或它们的任意组合。

```ts title=".opencode/plugins/example/index.ts"
import { Plugin } from "@opencode/plugin"

export default Plugin.define({
  id: "example",
  async setup(ctx) {
    await ctx.storage.set("loaded", true)
  },
})
```

要迁移现有的 OpenCode 1 插件，请参阅 [V1 插件迁移指南](migrate-v1.md)。

## 组成部分

每个部分都是该包的一个导出。所有部分的 SDK 都来自同一个 `@opencode/plugin` 依赖。

```json title="package.json"
{
  "name": "opencode-acme-plugin",
  "version": "1.0.0",
  "type": "module",
  "exports": {
    ".": "./src/index.ts",
    "./tui": "./src/tui.tsx",
    "./gui-experimental": "./gui/plugin.toml",
    "./rpc": "./src/rpc.ts"
  },
  "files": ["src", "gui"],
  "dependencies": {
    "@opencode/plugin": "latest"
  }
}
```

- **服务器**（`.` 或 `./server`）使用 `@opencode/plugin` 在 OpenCode 服务器中运行，添加工具、钩子、集成、命令和 agent。请参阅[服务器](server.md)，Effect API 请参阅 [Effect 插件](effect.md)。
- **TUI**（`./tui`）使用 `@opencode/plugin/tui` 在终端界面中运行。请参阅 [TUI](cli.md)。
- **GUI**（`./gui-experimental`）是由 OpenCode Desktop 加载的 `plugin.toml` 清单和 CommonJS 源码。请参阅 [GUI](gui/README.md)。
- **RPC**（`./rpc`）是一份带类型的契约，由服务器部分实现，供其他部分和客户端调用。请参阅 [RPC](rpc.md)。

插件的 `id` 来自其服务器部分的 `Plugin.define`。只有 GUI 部分而没有服务器部分的包，会用包名（或本地目录名）作为 `id`。TUI 部分声明自己的 `id`，GUI 部分则在其 `plugin.toml` 中声明。

<a id="load"></a>

## 加载

`.opencode/plugins/` 下的插件会自动加载，就像上面的本地示例。要从其他位置加载已发布的包或插件目录，请将它们加入 `opencode.json(c)` 的 `plugins`：

```jsonc title="opencode.jsonc"
{
  "$schema": "https://opencode.ai/config.json",
  "plugins": [
    "opencode-acme-plugin",
    "opencode-acme-plugin@1.2.0",
    "@acme/opencode-plugin",
    "./plugins/local",
    "../shared/plugin",
    "/absolute/path/plugin",
    "file:///home/me/plugins/local",
    {
      "package": "@acme/opencode-plugin",
      "options": {
        "agent": "reviewer",
        "strict": true,
      },
    },
  ],
}
```

- 一个条目会加载所有部分。TUI 会加载其服务器所加载插件的 TUI 部分，OpenCode Desktop 则会加载全局 `opencode.json(c)` 中插件的 GUI 部分。
- 只有 TUI 部分的包应放在 [`cli.json`](cli-configuration.md) 中。
- 本地插件目录如果在 `package.json` 中声明了 `name` 和 `exports`，就会通过这些字段加载各个部分，与已发布的包相同。没有这些字段时，使用其根目录下的文件名：`server`（否则为 `index`）、`tui` 和 `rpc`，扩展名为 `.ts`、`.tsx` 或 `.js`，以及用于 GUI 部分的 `plugin.toml`。
- 更多加载和配置选项请参阅[配置插件](configuration.md)。

## 发布

已发布的插件就是一个包含上述 `package.json` 的 npm 包。各部分使用与本地插件相同的默认导出。

```bash
npm publish
```

- 如果希望其他插件和客户端在导入你的 [RPC 契约](rpc.md)时不加载你的实现，请导出 `./rpc`。
- 通过 `files` 包含 GUI 文件夹。请参阅[打包](gui/README.md#package)。
- 使用与你目标 OpenCode 版本兼容的版本，并测试安装后的包，而不只是工作区中链接的副本。采用更新的 API 契约时，请发布兼容的插件更新。

- [Server](server.md) 在 OpenCode 服务器中添加工具、钩子、集成、命令和 agent。

- [TUI](cli.md) 为终端界面添加命令、路由、插槽和 Markdown 渲染器。

- [GUI](gui/README.md) 为 OpenCode Desktop 添加面板、命令、设置页面和原生集成。

- [RPC](rpc.md) 向其他部分和客户端提供服务器部分中带类型的方法和事件。
