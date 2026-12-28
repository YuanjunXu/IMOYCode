import { readFileSync } from "node:fs"
import { join } from "node:path"
import { blend, contrastRatio } from "../../packages/design/themes/color"
import type { HexColor } from "../../packages/design/themes/types"
import type { desktopPalette } from "../../packages/desktop/apps/desktop/tools/theme"
import type { desktopThemes } from "../../packages/desktop/apps/desktop/tools/themes"
import { extractBalanced, stripRust } from "../../packages/desktop/scripts/guardrails/rust-scan.mjs"

export function checkThemeColors(base: ReturnType<typeof desktopPalette>, themes: ReturnType<typeof desktopThemes>) {
  const modes = ["light", "dark"] as const
  for (const theme of themes) {
    for (const mode of modes) {
      const name = `${theme.id}/${mode}`
      // 默认主题使用基础色板，其他主题优先使用桌面端导出的覆盖值。
      const tokens = { ...base[mode], ...theme[mode] }
      function color(key: string): HexColor {
        const value = base.palette[tokens[key]] ?? tokens[key]
        if (!/^#[\da-f]{6}(ff)?$/i.test(value)) throw new Error(`${name} 缺少有效的不透明色 ${key}`)
        return `#${value.slice(1, 7).toLowerCase()}`
      }
      function contrast(label: string, ink: HexColor, surface: HexColor, min = 4.5) {
        const ratio = contrastRatio(ink, surface)
        if (ratio < min) {
          throw new Error(`${name} ${label} ${ink} / ${surface} 对比度 ${ratio.toFixed(2)}∶1，要求至少 ${min}∶1`)
        }
      }

      const window = color("background-bg-deep")
      const page = color("background-bg-base")
      const card = color("background-bg-layer-01")
      const input = color("background-bg-layer-02")
      const selected = color("background-bg-layer-03")
      const accent = color("background-bg-accent")
      const focus = color("border-border-focus")
      const faint = color("text-text-faint")
      if ([window, page, card, input].includes(selected)) throw new Error(`${name} 选中行与普通底色相同`)
      if (color("background-bg-contrast") !== accent || color("background-bg-icon-button-contrast") !== accent) {
        throw new Error(`${name} 主按钮与强调图标按钮底色不一致`)
      }
      contrast("设置页标题", color("text-text-base"), window)
      contrast("设置页说明", color("text-text-muted"), window)
      contrast("设置页辅助文字", faint, window)
      contrast("选中行标题和匹配文字", color("text-text-accent-hover"), selected)
      contrast("选中行正文", color("text-text-base"), selected)
      contrast("选中行辅助文字", color("text-text-muted"), selected)
      contrast("搜索框占位文字", faint, blend(input, page, 0.6))
      contrast("设置页筛选框占位文字", faint, blend(input, window, 0.6))
      contrast("搜索框悬停和聚焦时的占位文字", faint, input)
      contrast("搜索框文字", color("text-text-base"), input)
      contrast("聚焦描边与窗口", focus, window, 3)
      contrast("聚焦描边与页面", focus, page, 3)
      contrast("聚焦描边与卡片", focus, card, 3)
      contrast("聚焦描边与输入框", focus, input, 3)
      contrast("强调按钮文字", color("text-text-contrast"), accent)
      contrast("强调按钮图标", color("icon-icon-contrast"), accent, 3)
    }
  }
  return themes.length * modes.length
}

// 色板正确时，页面仍可能绕开共用控件，或把前景色写死。
export function checkDesktopColors(root: string) {
  const ui = "crates/opencode-ui/src"
  const shell = "apps/desktop/src/shell"
  const sidebar = shell + "/view/sidebar"
  const files = new Map<string, string>()
  function requireStyle(file: string, fn: string, ...roles: string[]) {
    const source = files.get(file) ?? stripRust(readFileSync(join(root, file), "utf8"))
    files.set(file, source)
    const start = source.search(new RegExp(`\\bfn\\s+${fn}\\b`))
    const where = `${file} · ${fn}`
    const open = start < 0 ? -1 : source.indexOf("{", start)
    const body = open >= 0 && extractBalanced(source, open, "{", "}")?.content.replace(/\s+/g, "")
    if (!body) throw new Error(`找不到配色检查位置 ${where}`)
    for (const role of roles) {
      if (!body.includes(role)) throw new Error(`${where} 应使用 ${role}`)
    }
    if (/\.(?:color|fill|hover)\((?:rune::)?Color::(?:WHITE|BLACK|hex|rgb)/.test(body)) {
      throw new Error(`${where} 需从主题读取颜色`)
    }
    return body
  }

  const palette = ui + "/palette.rs"
  const widgets = ui + "/widgets.rs"
  requireStyle(
    palette,
    "build",
    'on_fill=c(k!("text-text-contrast"))',
    ",on_fill,",
    'row_active:c(k!("background-bg-layer-03"))',
    'accent_hover:c(k!("text-text-accent-hover"))',
    'icon_contrast:c(k!("icon-icon-contrast"))',
    'border_focus:c(k!("border-border-focus"))',
    "search_bg:t.alpha(layer2,0.6)",
  )
  requireStyle(palette, "row_fill", "self.row_active")
  requireStyle(palette, "row_hover", "self.hover", "Color::TRANSPARENT")
  requireStyle(palette, "row_ink", "self.accent_hover")
  const navigation = ["row_fill(", "row_hover(", "row_ink("]
  requireStyle(widgets, "sidebar_item", ...navigation)
  requireStyle(shell + "/view/home/projects.rs", "nav_row", ...navigation)
  requireStyle(shell + "/view/home/projects.rs", "project_row_inner", "row_hover_surface(", "row_ink(")
  requireStyle(shell + "/view/home/servers.rs", "server_row", "row_hover_surface(", "row_ink(")
  requireStyle(sidebar + "/main_menu.rs", "action", "sidebar_item(")
  requireStyle(sidebar + "/main_menu.rs", "project_row", ...navigation)
  requireStyle(sidebar + "/section_head.rs", "row_ink", ".row_ink(")
  requireStyle(shell + "/navigation/row.rs", "render_session_row", ...navigation)
  requireStyle(sidebar + "/pinned_area/split.rs", "vertical_session", ...navigation)
  requireStyle(sidebar + "/pinned_area/split.rs", "horizontal_session", "row_fill(", "row_hover(")
  requireStyle(sidebar + "/sections/row.rs", "build_pill", "row_fill(", "row_ink(", ".on_fill")
  requireStyle(sidebar + "/sections/look.rs", "tab_body", ".bg_base")
  requireStyle("features/automations/src/list.rs", "list_row", ...navigation)
  requireStyle("features/narrow/src/tabs.rs", "tab_row", ...navigation)
  requireStyle(ui + "/panel_chrome.rs", "tree_row_in", ...navigation)
  requireStyle("crates/opencode-code-view/src/notes.rs", "plus_button_shell_impl", ".bg_accent", ".icon_contrast")
  requireStyle("crates/opencode-code-view/src/diff/view.rs", "diff_look", ".bg_accent", ".icon_contrast")
  requireStyle("features/terminal-surface/src/touch_keys.rs", "ctrl_pill_shell", ".bg_accent", ".on_fill")
  requireStyle(sidebar + "/main_menu.rs", "actions", ".bg_accent", ".on_fill", ".icon_contrast")
  requireStyle("features/narrow/src/tabs.rs", "drawer_for_height_inner", ".bg_accent", ".on_fill", ".icon_contrast")
  requireStyle(
    "crates/opencode-plugin-runtime/src/theme.rs",
    "palette",
    '"text-on-accent"=>p.on_fill',
    '"icon-on-accent"=>p.icon_contrast',
  )

  const settingsShell = "features/settings/src/shell.rs"
  requireStyle(settingsShell, "nav_item", "sidebar_item(")
  requireStyle(settingsShell, "sidebar_frame", ".fill(p.bg_base)")
  if (requireStyle(settingsShell, "panel_frame").includes(".fill(")) {
    throw new Error("设置页右侧面板应保持透明，单栏布局和侧栏独立填色")
  }
  requireStyle("features/settings/src/pages/mod.rs", "page_with", ".bg_deep", ".bg_base")
  requireStyle(widgets, "search_surface", ".search_bg", ".hover(p.layer2)", ".fill(p.layer2)", ".border_focus")
  requireStyle(widgets, "search_field", "search_surface(")
  const home = shell + "/view/home/search.rs"
  const settings = "features/settings/src/search/view.rs"
  requireStyle(home, "result_row", "row_fill(")
  requireStyle(settings, "results_with_inner", "row_fill(")
  requireStyle(settings, "highlight", "row_ink(")
  requireStyle(home, "field", "widgets::search_field(")
  requireStyle(shell + "/view/home/browse.rs", "view_impl", "widgets::search_field(")
  requireStyle(settings, "field_inner", "widgets::search_field(")
  requireStyle("features/automations/src/view.rs", "sidebar_header_inner", "widgets::search_field(")
  requireStyle("features/connect/src/view.rs", "picker", "widgets::search_field(")
  requireStyle("features/settings/src/pages/mod.rs", "filter_box", "widgets::search_surface(")
  requireStyle(
    "features/settings/src/pages/theme_picker.rs",
    "popover_portals_inner",
    "widgets::search_field(",
    "row_fill(",
  )
  requireStyle("crates/opencode-pickers/src/drawer.rs", "models", "widgets::search_field(")
  requireStyle("crates/opencode-pickers/src/manage_ui.rs", "search_row", "widgets::search_field(")
  requireStyle(ui + "/panel_chrome.rs", "filter_field_frame", "widgets::search_field(")
  requireStyle(ui + "/dialog.rs", "compact_search_row", "widgets::search_field(")
  requireStyle(ui + "/popup/search.rs", "search_field_frame", "widgets::search_surface(")
  requireStyle(ui + "/popover/mod.rs", "search_row", "widgets::search_field(")
  requireStyle(ui + "/popover/mod.rs", "composer_search_row", "widgets::search_field(")
  requireStyle(ui + "/popover/list.rs", "slide", ".row_active")
}
