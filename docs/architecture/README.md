# V2 Specifications

> [OpenCode v2.6.7](https://github.com/anomalyco/opencode/tree/e78283a2217c8c7501c5b45a4687ab1781f8e8c2/specs/v2) 的原始设计记录。状态为该版本的上游状态，源码引用中的 `packages/core` 等引擎路径对应当前仓库的 `engine/packages/core`。参阅 [IMOY 开发说明](../README.md)。

These documents explain V2 behavior that is difficult to recover from one source file. They are not API reference or a backlog.

## Authority

Authority follows the concern:

| Concern                                         | Owner                                                                                      |
| ----------------------------------------------- | ------------------------------------------------------------------------------------------ |
| HTTP operations and transport errors            | [Protocol](../../engine/packages/protocol/src) endpoint definitions assembled by Server `HttpApi` |
| Public domain shapes and durable event payloads | [Schema](../../engine/packages/schema/src)                                                        |
| Runtime behavior and persistence                | [Core](../../engine/packages/core/src)                                                            |
| Contributor-critical regression guardrails      | Upstream [AGENTS.md](https://github.com/anomalyco/opencode/blob/e78283a2217c8c7501c5b45a4687ab1781f8e8c2/AGENTS.md)                                                          |

Current specifications explain cross-module contracts without copying exact types. Decision records explain why a design was selected. Historical documents describe earlier states and may use obsolete names.

Generated clients follow the assembled public `HttpApi`. GitHub issues own active work; Git history preserves removed plans and scratchpads.

## Current Contracts

| Document                | Job                                                                                     |
| ----------------------- | --------------------------------------------------------------------------------------- |
| [Session](./session.md) | Explain prompt admission, execution, instructions, compaction, and recovery boundaries. |
| [Tools](./tools.md)     | Explain tool construction, registration, execution, and outcome laws.                   |
| [Push](./push.md)       | Describe the push notification message a phone client receives and how it replies.      |

## Decision Records

| Document                                                | Status                   | Job                                                                                                       |
| ------------------------------------------------------- | ------------------------ | --------------------------------------------------------------------------------------------------------- |
| [Event stream](./event-stream-architecture.md)          | Accepted and implemented | Record why public events use one encoded feed with independent queues.                                    |
| [Provider policy](./provider-policy.md)                 | Accepted and implemented | Allow or deny provider use and permission checks, with Console-managed statements having final authority. |
| [Identities](./identities.md)                           | Draft                    | Sign in once with a company identity provider and use the token for providers and MCP servers.            |
| [Gateway model discovery](./gateway-model-discovery.md) | Shipped                  | Discover a custom provider's models from its gateway's model list, authenticated like chat.               |

## Historical Context

| Document                                                                | Job                                                                                       |
| ----------------------------------------------------------------------- | ----------------------------------------------------------------------------------------- |
| [Catalog/config/plugin lifecycle](./catalog-config-plugin-lifecycle.md) | Preserve the option comparison that led to replayable Location-scoped catalog transforms. |

Do not add implementation checklists here. Put actionable work in GitHub issues and package-specific contributor guidance next to the code it governs.
