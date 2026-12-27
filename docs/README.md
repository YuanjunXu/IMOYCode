# IMOY 开发资料

本目录保留 OpenCode [v2.6.7](https://github.com/anomalyco/opencode/tree/e78283a2217c8c7501c5b45a4687ab1781f8e8c2) 对应的设计记录和开发示例。引擎更新不会覆盖这些资料。核对接口时，先看本仓库的[协议](../engine/packages/protocol/src)、[数据类型](../engine/packages/schema/src)和[实现](../engine/packages/core/src)。

## 选择开发入口

| 目标 | 优先阅读 |
| --- | --- |
| 在应用进程中使用引擎 | [产品适配层](../packages/product/loader.ts)、[SDK 入口](../engine/src/index.ts)、[实际调用](../script/smoke.ts)、[嵌入式 SDK](sdk/README.md)、[Effect](sdk/effect.md)、[Cloudflare](sdk/cloudflare.md) |
| 接入已有服务 | [客户端](sdk/client/README.md)、[Effect 客户端](sdk/client/effect.md)、[OpenAPI](../engine/packages/protocol/openapi.json) |
| 开发服务器插件 | [插件概览](plugins/README.md)、[服务端](plugins/server.md)、[Effect](plugins/effect.md)、[RPC](plugins/rpc.md)、[Effect RPC](plugins/effect/rpc.md)、[V1 迁移](plugins/migrate-v1.md) |
| 开发终端插件 | [TUI 接口](plugins/cli.md)、[CLI 插件配置](plugins/cli-configuration.md) |
| 开发桌面插件 | [Rune 插件入口](plugins/gui/README.md)、[当前宿主接口](../packages/desktop/crates/opencode-plugin-spec/docs/api.md) |
| 配置插件 | [加载与启用](plugins/configuration.md)、[权限规则](plugins/permissions.md) |
| 修改主题和交互 | [设计资源](../packages/design/README.md)、[交互模块](../packages/design/interactions/README.md) |
| 生成接口和维护依赖 | [维护工具](../script/maintenance/README.md) |
| 使用编辑器扩展 | [VS Code](../extensions/vscode/README.md) |

[上游开发概览](build.md)和各篇示例保留上游命令、包名和服务地址。IMOY 的 CLI 命令为 `imoy`，本地服务默认监听 `127.0.0.1:29151`。开发时依赖本仓库锁定的工作区包。桌面插件、终端插件和服务端插件的加载方式各自独立。

## 使用上游示例

| 上游示例 | IMOY 中的对应项 |
| --- | --- |
| `opencode` 命令 | `imoy` |
| `~/.config/opencode/` | `~/.imoy/config/` |
| `.opencode/` | `.imoy/` |
| `opencode.json`、`opencode.jsonc` | `imoy.json`、`imoy.jsonc` |
| 产品环境变量 `OPENCODE_*` | `IMOY_*` |

服务商、SDK 包名和协议字段沿用原名。实际生效路径可用 `imoy debug paths` 查看，目录覆盖规则见[配置与数据](../README.md#配置与数据)。

## 架构与设计状态

[原始索引](architecture/README.md)记录上游当时的状态。下表用于区分运行契约、设计决定和历史讨论。

| 状态 | 资料 |
| --- | --- |
| 会话和工具契约 | [会话执行、压缩和恢复](architecture/session.md)、[工具注册与执行](architecture/tools.md) |
| 跨端协议 | [推送与回复格式](architecture/push.md) |
| 已采纳的架构决定 | [事件流](architecture/event-stream-architecture.md)、[供应商策略](architecture/provider-policy.md) |
| 已发布的上游功能 | [网关模型发现](architecture/gateway-model-discovery.md) |
| 草案 | [统一身份](architecture/identities.md) |
| 历史方案 | [模型目录、配置与插件生命周期](architecture/catalog-config-plugin-lifecycle.md) |

架构资料来自 `specs/v2`。中文开发文档来自 `services/site/src/docs/content/zh/build` 以及相关配置页，保留代码示例，站点卡片和链接已转换为仓库内 Markdown。原始许可见 [LICENSE](../LICENSE)。
