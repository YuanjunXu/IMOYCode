import type { BunPlugin } from "bun"
import { readFileSync } from "node:fs"
import { join } from "node:path"

// 开发和打包共用同一份转换，仅作用于随产品加载的引擎模块。
const modules = [
  "packages/util/src/(?:global|global-roots|observability/logging)",
  "packages/client/src/pty-handoff",
  "packages/core/src/(?:config|config/discovery|config/plugin/source|plugin/plan|tool/plugin/cd)",
  "packages/core/src/(?:plugin/(?:skill|host)|push/watcher|session/to-session-error|tool/plugin/(?:image-generate|opencode|websearch))",
  "packages/core/src/(?:oauth/page|snapshot|codemode/tool|machine/driver|skill/discovery)",
  "packages/core/src/(?:flag/resolve|model|model-resolver|repository|pty|shell|tool/plugin/shell|worktree|codemode/api)",
  "packages/core/src/(?:database/v1-migration\\.bun|filesystem/watcher-binding|image/photon-wasm\\.node|pty/pty\\.node)",
  "packages/core/src/(?:persistent-pty/(?:binary\\.(?:node|bun)|daemon)|ripgrep/binary)",
  "packages/core/src/plugin/provider/(?:opencode|claude-agent/claude/io)",
]
const templates = "packages/core/src/(?:session/runner/prompt|plugin/(?:system-prompt|command))/[a-zA-Z0-9_.-]+"
const skills = "packages/core/src/plugin/skill/(?:opencode|opencode-api|report|opencode/api(?:/[a-z0-9_-]+)*)\\.md"
const engineRoot = join(import.meta.dirname, "../../engine")
const engine = engineRoot.replaceAll("\\", "/").split("/").map(RegExp.escape).join("/")
export const productFilter = new RegExp(
  ("^" + engine + "/(?:(?:" + modules.join("|") + ")\\.ts|" + templates + "\\.txt|" + skills + ")$").replaceAll(
    "/",
    "[/\\\\]",
  ),
)

const paths = JSON.stringify(join(import.meta.dirname, "paths.ts").replaceAll("\\", "/"))

// 升级前用目标版本源码检查目录映射，避免加载器未命中时退回上游目录。
export function checkProductPaths(read: (file: string) => string) {
  const check = (file: string, expected: string[]) => {
    const path = join(engineRoot, file)
    const source = productFilter.test(path) && productSource(path, read(file))
    if (!source || expected.some((part) => !source.includes(part))) {
      throw new Error(`请检查 IMOY 路径适配 engine/${file}`)
    }
  }
  check("packages/util/src/global-roots.ts", [paths])
  check("packages/util/src/global.ts", [
    '"#global-roots"',
    "tmp, bin, log } = roots(",
    "\n  bin,",
    "\n  log,",
    "process.env.IMOY_TEST_HOME",
    "process.env.IMOY_CONFIG_DIR",
  ])
  check("packages/core/src/config/discovery.ts", ['"imoy.json"', '"imoy.jsonc"', '".imoy"'])
}

const imageGenerationPrompt = [
  "When asked to create or edit an image, call this tool. A prompt alone leaves the request unfinished. In Code Mode, call `tools.generate_image` inside `execute`.",
  "Choose defaults for optional details. Ask only for missing essentials, such as the source image for an edit.",
  "If a follow-up like “写实风格” clarifies a pending image request, combine it with the original request and generate the image now.",
  "For requests limited to prompt writing, advice, or image analysis, respond in text only.",
  "A job ID means the request started. On completion, share the saved image path or explain the failure.",
].join("\n")

function promptSource(source: string) {
  return source
    .replace(/\bOpenCode\b(?! (?:Go|Console|Zen|Web Search)\b)/g, "IMOY")
    .replaceAll("You are opencode,", "You are IMOY,")
    .replaceAll("~/.config/opencode/", "~/.imoy/config/")
    .replaceAll("$XDG_CONFIG_HOME/opencode/", "$XDG_CONFIG_HOME/imoy/")
    .replaceAll("~/.local/share/opencode/log/opencode.log", "~/.imoy/logs/imoy-local.log")
    .replaceAll(".opencode`", ".imoy`")
    .replaceAll(".opencode/", ".imoy/")
    .replaceAll("anomalyco/opencode", "YuanjunXu/IMOYCode")
    .replace(/\bOPENCODE_(?!TOOL_GUIDANCE\b)/g, "IMOY_")
    .replace(/\bopencode(?=\.json|\.log|-<channel>| (?:api|mcp|service|run|serve|--))/g, "imoy")
    .replace(/\bopencode(?= (?:version|config|[Ii]ssue)|, changing)/g, "IMOY")
}

export function productSource(file: string, source: string) {
  const id = file.replaceAll("\\", "/")
  if (id.endsWith(".txt") || id.endsWith(".md")) return "export default " + JSON.stringify(promptSource(source))
  if (id.endsWith("/core/src/tool/plugin/image-generate.ts")) {
    source = source.replace('"Generates a new image, or edits existing ones."', JSON.stringify(imageGenerationPrompt))
  }
  if (id.endsWith("/util/src/global-roots.ts")) return "export { roots } from " + paths
  if (id.endsWith("/util/src/global.ts")) {
    source = source
      .replace("const { data, cache, config, state, tmp }", "const { data, cache, config, state, tmp, bin, log }")
      .replace('bin: path.join(cache, "bin"),', "bin,")
      .replace('log: path.join(data, "log"),', "log,")
  }
  if (id.endsWith("/util/src/observability/logging.ts")) {
    source = source.replaceAll("opencode.log", "imoy.log").replace("opencode-${channel", "imoy-${channel")
  }
  if (id.endsWith("/core/src/plugin/plan.ts")) {
    source = source.replace(
      'path.join(global.home, ".opencode", "plan")',
      'path.join(path.dirname(global.bin), "plan")',
    )
  }
  if (id.endsWith("/core/src/oauth/page.ts")) {
    source = source.replace(/const WORDMARK = [^]*?<\/svg>`/, 'const WORDMARK = "<strong>IMOY</strong>"')
  }
  if (id.includes("/core/src/") && !id.includes("/plugin/provider/")) {
    source = source
      .replaceAll('".opencode"', '".imoy"')
      .replaceAll('".opencode-version"', '".imoy-version"')
      .replaceAll("project .opencode/", "project .imoy/")
      .replaceAll("invocation.env.OPENCODE =", "invocation.env.IMOY =")
      .replaceAll("opencode service ", "imoy service ")
      .replaceAll("opencode version:", "IMOY version:")
      .replaceAll("an opencode issue", "an IMOY issue")
      .replace(/\bOpenCode\b(?! (?:Go|Console|Zen|Web Search)\b)/g, "IMOY")
      .replaceAll("opencode.json", "imoy.json")
  }
  // 服务商密钥、快照格式、工具占位符和原生库编译标记属于上游协议。
  return source.replace(/\bOPENCODE_(?!API_KEY\b|CODEMODE_SNAPSHOT\b|TOOL_GUIDANCE\b|LIBC\b)/g, "IMOY_")
}

export const productPlugin: BunPlugin = {
  name: "imoy-product",
  setup(build) {
    build.onLoad({ filter: productFilter }, ({ path }) => {
      const source = readFileSync(path, "utf8")
      const contents = productSource(path, source)
      return { contents, loader: path.endsWith(".ts") ? "ts" : "js" }
    })
  },
}
