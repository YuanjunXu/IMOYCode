# 模型思考档位

`imoy.model-reasoning` 是 IMOY 的可选服务端插件。它为自定义供应商中能匹配原厂目录的模型补充思考档位。Desktop、TUI 和 CLI 共用服务端返回的 `variants`。

## 启用

以下两种方式任选一种。使用远程服务时，插件目录应在服务端。

- **本地开发**　在已有 `imoy.json` 的 `plugins` 数组中追加插件目录的绝对路径，保留其他插件。把下面的路径换成实际仓库路径。

  ```json
  {
    "plugins": ["D:/Code/IMOYCode/packages/plugins/model-reasoning"]
  }
  ```

- **独立安装**　将本目录中的 `package.json`、`index.ts`、`mapping.ts` 和 `rules.ts` 放入 IMOY 配置目录的 `plugins/model-reasoning/` 子目录。默认位置是 `~/.imoy/config/plugins/model-reasoning/`。CLI 服务会自动发现插件，无须安装依赖或编辑配置文件。

重新加载配置或重启 IMOY 服务后，使用 `imoy plugin list` 查看已加载的插件。移除手动添加的插件路径，或将自动发现的目录移出 `plugins/`，即可停用。也可在项目配置的 `plugins` 数组中追加 `"-imoy.model-reasoning"` 单独停用。

## 配置优先级

- 未声明 `capabilities.reasoning` 的模型参与自动匹配。已有的 `capabilities.reasoning` 会整体替换自动档位，`variants` 仍按 ID 覆盖或追加。若要从手动档位切换到自动档位，只需移除该模型的 `capabilities.reasoning` 字段。保留其他能力和 `settings.reasoningEffort` 等默认选项。
- 保留已识别的供应商档位子集和专属参数。插件使用引擎提供的模型快照，不额外请求模型列表，不写入用户配置。OpenAI 格式的原始列表目前只向插件提供经引擎处理的结果，无法据此确认中转服务实际开放的全部档位。
- 匹配依据是供应商协议包和模型 ID。原厂供应商、未知协议、缺少对应模板的模型继续沿用引擎行为。模型级别的 `package`、`modelID` 覆盖可能晚于插件执行。切换协议或使用自定义别名时，如插件看不到实际路由，可用该模型的显式能力配置。

## 协议示例

| 目标协议和模型                                       | 自动处理                                                                     |
| ---------------------------------------------------- | ---------------------------------------------------------------------------- |
| OpenAI Responses、Azure Responses 的 `gpt-6.3-astra` | Low、Medium、High、XHigh、Max                                                |
| OpenAI Chat Completions 的同一模型                   | Low、Medium、High、XHigh                                                     |
| OpenRouter                                           | 使用完整的厂商前缀匹配目录，保留嵌套的 `reasoning` 选项                      |
| Anthropic Messages                                   | 根据模板使用自适应思考或令牌预算                                             |
| Gemini                                               | 区分 Generate Content 的 `thinkingConfig` 与 Interactions 的 `thinkingLevel` |
| DeepSeek V4、Kimi K3                                 | 按各自模板提供档位，DeepSeek 同时设置思考开关                                |
| 阿里云、智谱、MiniMax、MiMo                          | 根据匹配的协议和型号提供预算、强度或开关                                     |

具体档位随本地模型目录变化。普通中转不会自动增加 Ultra 或 Persistent。已确认支持持久模式的 Responses 服务可以继续在 `capabilities.reasoning.effort` 中声明 `disabled`，由引擎映射为 Persistent。

## 验证

在本插件目录执行下列命令。联调用例使用临时配置和模拟接口，无须真实模型密钥。

```powershell
..\..\..\bun.ps1 run typecheck
..\..\..\bun.ps1 run test test/mapping.test.ts test/plugin.test.ts
```
