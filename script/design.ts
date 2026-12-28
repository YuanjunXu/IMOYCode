import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs"
import { dirname, join, relative } from "node:path"
import { format } from "prettier"
import type { FileIconName } from "@imoy/design/icons"
import { DEFAULT_THEME_ID } from "../packages/design/themes/machine"
import { spinnerCss } from "../packages/design/script/generate-spinner"
import { defaultOverrides, readThemeTokens } from "../packages/design/script/tokens"
import { readPresets } from "@imoy/design/themes/presets"
import { appIconPath, iconNames as apps } from "../packages/design/icons/app"
import { fileIconPath } from "@imoy/design/icons/file"
import { desktopPalette } from "../packages/desktop/apps/desktop/tools/theme"
import { checkDesktopColors, checkThemeColors } from "./lib/design-colors"

const action = process.argv[2]
if (action !== "build" && action !== "check") throw new Error("bun script/design.ts <build|check>")

const root = join(import.meta.dir, "..")
const design = join(root, "packages/design")
const desktop = join(root, "packages/desktop/apps/desktop")

function output(path: string, content: string) {
  if (existsSync(path) && readFileSync(path, "utf8") === content) return
  const file = relative(root, path)
  if (action === "check") {
    console.error("请运行 design:build 更新 " + file)
    process.exit(1)
  }
  mkdirSync(dirname(path), { recursive: true })
  writeFileSync(path, content)
  console.log("更新 " + file)
}

function assets(folder: "file-icons" | "provider-icons" | "app-icons") {
  const files = readdirSync(join(design, folder))
    .filter((file) => /\.(svg|png)$/.test(file))
    .sort()
  if (!files.length) throw new Error("没有图标 " + folder)
  const invalid = files.find((file) => !/^[a-z0-9][a-z0-9_-]*\.svg$/.test(file) && folder !== "app-icons")
  if (invalid) throw new Error("图标文件名或格式无效 " + invalid)
  return files
}

function iconIndex(path: string, names: string[]) {
  if (new Set(names).size !== names.length) throw new Error("图标名称重复 " + path)
  const items = names.map((name) => `  ${JSON.stringify(name)},`).join("\n")
  output(
    join(design, path),
    `// 由 design:build 生成。

export const iconNames = [
${items}
] as const

export type IconName = (typeof iconNames)[number]
`,
  )
}

const files = assets("file-icons")
  .reverse()
  .map((file) => {
    const name = file
      .slice(0, -4)
      .split("-")
      .map((part) => part[0].toUpperCase() + part.slice(1))
      .join("")
    if (fileIconPath(name as FileIconName) !== "file-icons/" + file) {
      throw new Error("无法映射文件图标 " + file)
    }
    return name
  })
const providers = assets("provider-icons").map((file) => file.slice(0, -4))
if (!providers.includes("synthetic")) throw new Error("缺少供应商默认图标")
const appFiles = new Set(apps.flatMap((name) => [appIconPath(name), appIconPath(name, "dark")]))
for (const file of assets("app-icons")) {
  if (!appFiles.delete("app-icons/" + file)) throw new Error("未映射应用图标 " + file)
}
if (appFiles.size) throw new Error("缺少应用图标 " + [...appFiles].join(", "))
iconIndex("icons/file/types.ts", files)
iconIndex("icons/provider.ts", providers)

const presets = readPresets()
const tokens = readThemeTokens()
const base = desktopPalette(tokens)
const primitiveColors = Object.fromEntries(
  Object.entries(base.palette)
    .filter(([key]) => !key.startsWith("alpha-"))
    .map(([key, color]) => ["v2-" + key, color]),
)

const defaults = presets.find((theme) => theme.id === DEFAULT_THEME_ID)!
const overrides = defaultOverrides(tokens, primitiveColors)
defaults.light.v2Overrides = overrides.light
defaults.dark.v2Overrides = overrides.dark
output(join(design, "themes/presets", defaults.id + ".json"), JSON.stringify(defaults, null, 2) + "\n")
output(join(design, "interactions/spinner-frames.css"), spinnerCss())

async function generated(path: string, source: string) {
  const code = await format("// 由 design:build 生成。\n" + source, {
    parser: "typescript",
    printWidth: 120,
    semi: false,
  })
  output(join(design, "themes", path), code)
}

// 先更新基础色，再加载依赖它的解析器。
await generated(
  "v2/default-primitives.ts",
  `
  import type { V2ColorValue } from "../types"

  export const V2_PRIMITIVES_DEFAULT: Record<string, V2ColorValue> = ${JSON.stringify(primitiveColors)}
`,
)
const { resolveThemeSwatch } = await import("../packages/design/themes/swatch")
const swatches = Object.fromEntries(
  presets.map((theme) => [
    theme.id,
    { dark: resolveThemeSwatch(theme, "dark"), light: resolveThemeSwatch(theme, "light") },
  ]),
)
await generated(
  "swatches.gen.ts",
  `
  import type { ThemeSwatchColors } from "./swatch"

  export const BUNDLED_THEME_SWATCHES = ${JSON.stringify(swatches)} as const satisfies Readonly<Record<string, { readonly dark: ThemeSwatchColors; readonly light: ThemeSwatchColors }>>
`,
)
const { desktopThemes } = await import("../packages/desktop/apps/desktop/tools/themes")
const themes = desktopThemes(presets)
// 桌面色样和 Web 预加载目录与主题选择器共用顺序。
const band = (colors: (typeof swatches)[string]["light"]) =>
  [colors.sidebar, colors.stage, colors.surface, colors.primary, colors.accent]
    .map((hex) => hex.replace("#", "0x"))
    .join(", ")
output(
  join(desktop, "../../crates/opencode-ui/src/themes/catalog.rs"),
  `// 由 design:build 生成。
#[cfg(any(target_arch = "wasm32", bundle_themes))]
pub(super) const DEFAULT_NAME: &str = ${JSON.stringify(defaults.name)};

#[cfg(target_arch = "wasm32")]
pub(super) static BUNDLED_HEADERS: &[(&str, &str)] = &[
${themes
  .slice(1)
  .map(({ id, name }) => `    ("${id}", ${JSON.stringify(name)}),`)
  .join("\n")}
];

pub(crate) static SWATCHES: &[(&str, [u32; 5], [u32; 5])] = &[
${themes.map(({ id }) => `    ("${id}", [${band(swatches[id].light)}], [${band(swatches[id].dark)}]),`).join("\n")}
];
`,
)
output(join(desktop, "assets/theme.json"), JSON.stringify(base, null, 1) + "\n")
output(join(desktop, "assets/themes.json"), JSON.stringify(themes, null, 1) + "\n")

if (action === "check") {
  const variants = checkThemeColors(base, themes)
  checkDesktopColors(join(root, "packages/desktop"))
  console.log(`配色一致性检查通过，覆盖 ${variants} 种明暗配色和桌面端的导航、搜索与强调按钮`)
}

console.log(
  `${themes.length} 套主题，${files.length} 个文件图标，${providers.length} 个供应商图标，${apps.length} 个应用`,
)
