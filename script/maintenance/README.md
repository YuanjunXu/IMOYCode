# 维护工具

这些命令从仓库根目录执行，基于 OpenCode `v2.6.7`。生成器读取 [固定引擎](../../engine/upstream.json)，写入 `dist/maintenance/`。日常构建继续使用引擎原有文件。修改引擎版本用 [engine:update](../engine.ts)。

## 生成与核对

```powershell
.\bun.ps1 run catalog:sync
.\bun.ps1 run catalog:sync --check
.\bun.ps1 run client:generate
.\bun.ps1 run client:generate --check
```

| 命令 | 来源、输出与核对范围 |
| --- | --- |
| `catalog:sync` | 读取 [Core 模型快照](../../engine/packages/core/src/models-dev/snapshot.txt)，调用引擎的模型生成器，将同一份数据写到 `ai/src/providers/catalog` 和 `ai-rs/crates/opencode-ai/catalog`。两份必须一致。`--check` 再与当前引擎的内置模型目录比较。 |
| `client:generate` | 从当前协议生成 `client/src` 中的 Promise、Effect 客户端。将桌面插件清单格式和类型复制到 `plugin/gui-experimental`。`--check` 将重新生成的客户端与引擎文件逐字节比较。 |
| `client:generate --rust` | 额外生成 `cli-rs/crates` 中的原生接口、请求构造器、标志、操作清单、调用样例与脚本插件类型，需安装 `rustfmt`。生成后加 `--check --rust` 可再次生成并对照本地产物。 |

`--check` 只在临时目录中生成内容，不修改输出目录。要试用另一份模型源，在 `catalog:sync` 后加 `--from-models-dev <本地文件或 HTTPS 地址>`。仅添加 `--from-models-dev` 时会请求上游的 models.dev 目录。默认离线使用随仓库提供的快照。

上游 `ai` 的 `catalog` 和 `client` 的 `generate` 假定相邻目录存在完整 Rust 工程。这里保留上游引擎文件，统一从根目录执行以上命令。所需的模型同步和原生接口生成逻辑已经提取到本目录。原生接口可供开发核对，完整 Rust CLI、插件运行宿主和 Rust AI SDK 不在构建范围内。

## 依赖升级

先核对实际使用的版本。下列预演使用本次恢复时的版本。

```powershell
.\bun.ps1 run upgrade:opentui --check
.\bun.ps1 run upgrade:mcp --check
.\bun.ps1 run upgrade:opentui 0.9.18 --dry-run
.\bun.ps1 run upgrade:mcp 2.4.0 --dry-run
```

- OpenTUI 预演列出待改清单。指定 `--snapshot <版本>` 可使用快照版本。实际升级会同步根目录版本表、产品依赖和覆盖项，再核对锁文件中的平台包。插件公开的 peer 版本范围保持不变。
- MCP 预演会在隔离的临时目录安装指定客户端并重建补丁，可能需要联网。每个修改都需要在 ESM 和 CommonJS 中分别匹配一次。若目标版本已改动相关代码，查看脚本列出的修改名称再决定如何移植。
- 同版本重建会对照仓库内补丁的每个字节。上游 `v2.6.7` 的脚本缺少响应流提前结束的错误码、回调和类型声明。这里合入[上游修复 #75812](https://github.com/anomalyco/opencode/commit/aef4b2bd76cd002525ab5257ecda89a8b0989b23)，覆盖 [MCP 客户端](../../engine/packages/core/src/mcp/client.ts) 已经使用的 `ResponseStreamEnded`。
- 确定目标版本后将示例版本改为目标版本并去掉 `--dry-run` 即可应用。MCP 使用根工作区的 `overrides` 覆盖引擎声明，版本回到引擎固定值时移除相应覆盖项。应用失败后，工具恢复清单、补丁与锁文件并尝试按原锁文件重新安装。
- 完成后运行相应的 `--check`、`.\bun.ps1 run typecheck` 和 `.\bun.ps1 run engine:check`。引擎升级后如保留了 MCP 覆盖项，也要核对新引擎声明。

上游来源包括 `packages/ai-rs/script/sync-catalog.ts`、`packages/cli-rs/script/gen`、`packages/cli-rs/script/rust`、`packages/cli-rs/crates/plugin-abi/schema/v2.json` 和根目录的两个升级脚本。原始许可见 [LICENSE](../../LICENSE)。
