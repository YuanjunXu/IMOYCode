# 交互逻辑

这些模块来自 OpenCode v2.6.7 的 `packages/ui/src`。主入口 `@imoy/design/interactions` 导出状态、事件和计算函数。调用方负责渲染、调度、测量和清理。它们不会自动改变桌面或 TUI 的显示。

| 功能 | 源码 |
| --- | --- |
| 流式回答自动跟随、手动暂停、恢复跟随 | [auto-scroll-machine](auto-scroll-machine.ts) |
| 文本渐显、打字与光标、数字过渡 | [text-reveal](text-reveal-machine.ts)、[typewriter](typewriter-machine.ts)、[animated-number](animated-number-machine.ts) |
| 扫光与雷达等待动画 | [text-shimmer](text-shimmer/machine.ts)、[spinner-radar](spinner-radar.ts) |
| 图片过渡、缩放、平移 | [image-flight](image-flight-machine.ts)、[image-zoom](image-zoom-machine.ts) |
| 面板尺寸调整、滚动条及拖动 | [resize-handle](resize-handle-machine.ts)、[scroll-view](scroll-view-machine.ts) |
| 列表搜索、键盘导航、异步联想 | [list](list-machine.ts)、[navigation](search-list/navigation.ts)、[typeahead](typeahead/machine.ts) |
| 提示消息和弹窗生命周期 | [toast](toast/machine.ts)、[dialog](dialog-machine.ts) |

## 入口与依赖

- `@imoy/design/interactions/solid` 导出 SolidJS 输入联想控制器和旋转动画相位同步函数。
- `@imoy/design/interactions/tuning` 导出动效参数、预设、倍速及调试动作，浏览器设置使用 `imoy.motion.v2`。通过 `interactions/fields` 使用可选的 Knobs 字段适配器。
- `@imoy/design/interactions/spinner.css` 包含点阵动画遮罩，作用于 `data-slot="spinner-dots"`。修改 [点阵算法](spinner-radar.ts) 后运行 `design:build`。
- `@imoy/design/interactions/text-shimmer.css` 提供文字扫光样式。使用者负责将状态机输出应用到相应的 DOM 属性。

```ts
import { createAutoScrollState, createAnimatedNumberState } from "@imoy/design/interactions"

const scroll = createAutoScrollState(true)
const counter = createAnimatedNumberState(0)
```

在仓库根目录运行 `.\bun.ps1 run --cwd packages/design test ./interactions` 可单独验证此目录。
