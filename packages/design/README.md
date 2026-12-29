# IMOY 设计资源

`@imoy/design` 基于本机 OpenCode `v2.6.7` 的 `packages/ui`，源提交为 `e78283a2217c8c7501c5b45a4687ab1781f8e8c2`。本目录由产品独立维护，`engine:update` 不会覆盖它。

## 更新资源

在仓库根目录执行以下命令。生成过程只读取本仓库的文件。

```powershell
.\bun.ps1 run design:build
.\bun.ps1 run design:check
```

`design:build` 更新有变化的图标索引、基础色阶、默认主题覆盖项、主题色样、[Rune 主题目录](../desktop/crates/opencode-ui/src/themes/catalog.rs)、雷达动画帧和[桌面主题文件](../desktop/apps/desktop/assets)。`design:check` 只读核对生成结果和界面配色。修改桌面主题后重新构建桌面程序，Rune 继续使用原路径下的 JSON。

默认主题 `oc-2.json` 的 `v2Overrides` 由 [V2 样式](tokens/theme.css)和[色板](tokens/colors.css)生成。浅色取自 `:root`，深色取自 `[data-color-scheme="dark"]`。修改浅色时一并核对显式的 `[data-color-scheme="light"]` 块。其余 6 个主题独立维护。

| 修改内容 | 源文件与用途 |
| --- | --- |
| 基础配色 | [tokens](tokens) 提供 V2 色板和语义变量。[tokens/v1](tokens/v1) 保留旧版 CSS，按需单独引入。 |
| 主题 | [themes/presets](themes/presets) 包含 7 套明暗配置。文件名与 `id` 一致，字段见[主题格式](themes/desktop-theme.schema.json)。 |
| 桌面生成逻辑 | [theme.ts](../desktop/apps/desktop/tools/theme.ts) 从 V2 CSS 提取 `theme.json`。[themes.ts](../desktop/apps/desktop/tools/themes.ts) 解析预设生成 `themes.json`。默认主题 `oc-2` 的 V2 配色来自前者。 |
| 通用图标 | [catalog.ts](icons/catalog.ts) 提供图稿和别名。[registry.ts](icons/registry.ts) 供 DOM 环境注册自定义图标。 |
| 专用图标 | [文件](file-icons)和[供应商](provider-icons)索引由文件名生成。新增[应用图标](app-icons)时同步维护[应用映射](icons/app.ts)，其中 Zed 有独立深色图稿。 |
| 动效 | [motion](motion) 提供弹簧、帧循环、滑块、减少动态效果和 DOM 动画。`motion/solid` 按需引入 SolidJS 适配器。 |
| 交互逻辑 | [interactions](interactions) 提供自动滚动、文本及数字动效、图片手势、分栏调整、联想列表、提示与弹窗状态管理。 |

## 配色一致性检查案例

在仓库根目录运行 `.\bun.ps1 run design:check`。[检查脚本](../../script/lib/design-colors.ts) 逐一核对内置主题的浅色和深色模式，并检查主要控件是否使用共享样式。文字对比度至少为 4.5∶1，聚焦描边和强调按钮图标至少为 3∶1。失败时按提示定位主题和模式，或对应的 Rust 函数。

用同一套主题在桌面端对照以下场景，再切换明暗模式复查。切换系统蓝和石墨色时，核对页面底色、正文和图标的变化。用橙色查看聚焦描边，用奶油色查看按钮前景和侧栏底色。

| 操作 | 预期表现 |
| --- | --- |
| 在项目、最近会话、置顶、手动排序、自动化和设置之间切换 | 选中行底色和标题色一致，悬停选中项时颜色不叠加，普通会话行与侧栏融为一体。 |
| 切换设置里的布局、终端位置和扩展页签，展开主题或语言菜单 | 选中项使用与导航相同的浅色底和强调色文字，图标跟随文字。普通悬停比选中更淡，当前值保留勾号。 |
| 编辑自动化计划，选择工作日并修改内容 | 计划类型和星期使用选中行配色。保存按钮可用时显示实心主色，悬停和按下时文字保持清晰。 |
| 切换设置开关、勾选复选框 | 开启或勾选时使用主色底，滑块和勾号使用对应的对比色，关闭时恢复中性底色。 |
| 在首页、设置、模型筛选、自动化和选择弹窗中悬停、聚焦、输入、清空 | 空闲底色使用第二层背景色，透明度为 40%，悬停、聚焦或有内容时使用实色。聚焦时显示主题描边，结果选中行使用导航选中底色。 |
| 打开设置，切换页面并滚动，再缩窄窗口 | 双栏和单栏都使用主题的页面底色，吸顶标题与面板同色且遮住滚动内容。 |
| 在宽窗口和窄窗口查看新建会话按钮 | 按钮文字与加号使用主题指定的强调色前景。错误、警告等状态保留各自的语义色。 |

## 使用入口

```ts
import { chooseIconName, fileIconPath, providerIconPath } from "@imoy/design/icons"
import { resolveThemeV2, type DesktopTheme } from "@imoy/design/themes"
import theme from "@imoy/design/themes/oc-2.json"

const file = fileIconPath(chooseIconName("src/main.rs", "file", false))
const provider = providerIconPath("anthropic")
const colors = resolveThemeV2(theme as DesktopTheme)
```

图标路径相对本包根目录，例如 `file-icons/rust.svg`。静态资源可通过 `@imoy/design/file-icons/rust.svg` 等子路径引用。CSS 入口为 `@imoy/design/tokens`、`@imoy/design/tokens/v1` 和 `@imoy/design/motion/animations.css`。

桌面和 WebGPU 继续共用 Rune 组件。TUI 保留 OpenTUI 和现有主题逻辑。此包未引入整套 SolidJS 页面或组件库，图标、附加字体和动效入口供后续功能选用。

## 字体、音效与来源

- [OpenCode 许可](LICENSE) 随源码保留。动效的原始来源见[模块说明](motion/README.md)。
- [JetBrains Mono Nerd Font Mono](fonts/JetBrainsMonoNerdFontMono-Regular.woff2) 随附 [JetBrains Mono 2.304](fonts/JetBrainsMono-OFL.txt) 和 [Nerd Fonts 3.4.0](fonts/NerdFonts-LICENSE.txt) 的许可文件。上游原文见 [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono/blob/v2.304/OFL.txt) 和 [Nerd Fonts](https://github.com/ryanoasis/nerd-fonts/blob/v3.4.0/LICENSE)。
- 上游 Inter 与[桌面现有文件](../desktop/apps/desktop/assets/fonts/InterVariable.ttf)内容一致，沿用[现有字体及许可](../desktop/apps/desktop/assets/fonts)。
- [桌面音效](../desktop/apps/desktop/assets/sounds)保留 45 个 WAV，[终端音效](../tui/assets/audio)保留 5 个 MP3，现有加载路径不变。
