import { mkdirSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import pin from "../../../engine/upstream.json"
import { root, type Revision } from "../../lib/upstream"
import { collect, scope, type Changes } from "./changes"

const labels = { engine: "引擎", custom: "定制端", other: "其他上游模块" }
const status: Record<string, string> = { A: "新增", D: "移除", M: "修改", R: "重命名", T: "类型变化" }

function code(value: string) {
  return "`" + value.replaceAll("`", "ˋ").replace(/[\r\n]/g, " ") + "`"
}

function describe(data: Changes) {
  const features = data.commits.filter((commit) => commit.feature)
  const count = (area: string) => data.files.filter((file) => file.scope === area).length
  const overview = [
    `共 ${data.files.length} 个文件变化，涉及引擎 ${count("engine")} 个、定制端 ${count("custom")} 个、其他 ${count("other")} 个。`,
    `${data.commits.length} 条非合并提交中有 ${features.length} 条标记为新功能，新增模块 ${data.addedModules.length} 个。`,
    `HTTP 操作变化 ${data.operations.length} 项，实验开关变化 ${data.switches.length} 项，本地引用命中 ${data.references.length} 处。`,
  ]
  const review = [
    ...data.warnings,
    ...data.operations.filter((op) => op.status === "D").map((op) => "上游移除接口 " + op.name),
  ]
  const mixed = features.filter((item) => item.area === "mixed")
  if (mixed.length) review.push(`${mixed.length} 条新功能提交同时改动引擎和定制端，请核对配套改动。`)
  return { overview, features, review }
}

function markdown(data: Changes, name: string) {
  const { from, to } = data
  const { overview, features, review } = describe(data)
  const link = (revision: Revision) =>
    `[${revision.tag} · ${revision.commit.slice(0, 10)}](${pin.repository}/commit/${revision.commit})`
  const lines = [
    `# OpenCode ${from.tag} → ${to.tag}`,
    "",
    `${link(from)} → ${link(to)}　[完整文件与提交清单](./${name}.json)`,
    "",
    ...overview.map((line) => "- " + line),
    "",
    "引擎升级只同步固定清单内的包和许可。CLI、TUI、Desktop 仅供参考，涉及多端的功能可能需要单独适配。",
  ]
  if (to.tag === "dev") lines.push("", "> dev 为开发分支预览，不能用于引擎升级。")
  const section = (title: string, entries: string[]) => {
    if (entries.length) lines.push("", "## " + title, "", ...entries.map((text) => "- " + text))
  }
  section("需要人工检查", review)
  section("新增与移除的模块", [
    ...data.addedModules.map((path) => "新增 " + code(path)),
    ...data.removedModules.map((path) => "移除 " + code(path)),
  ])
  for (const release of data.releases) {
    section(release.tag + " 发布亮点", release.highlights)
    section(
      release.tag + " 上游改进",
      release.improvements.map((item) => `**${item.module}**　${item.text}`),
    )
  }

  lines.push("", "## 新功能提交", "", "按实际改动路径分组。feat 和 feature 标记是线索，可能包含后续已撤回的改动。")
  if (!features.length) lines.push("", "未发现带新功能标记的提交。")
  const groups = {
    mixed: "引擎与定制端同时变更",
    engine: "涉及引擎",
    custom: "定制端（仅参考）",
    other: "其他上游模块（仅参考）",
  }
  for (const [key, title] of Object.entries(groups)) {
    const group = features.filter((item) => item.area === key)
    if (!group.length) continue
    lines.push("", "### " + title, "")
    for (const { hash, subject, modules } of group) {
      const paths = modules.map((item) => item.replace(/^packages\//, "")).join(", ")
      lines.push(`- [${hash.slice(0, 10)}](${pin.repository}/commit/${hash}) ${code(subject)}　${code(paths)}`)
    }
  }

  section(
    "HTTP 接口",
    data.operations.map((op) => {
      const ids = [...new Set([op.oldId, op.id].filter(Boolean))].join(" → ")
      return [status[op.status], code(op.name), ids && code(ids), op.summary].filter(Boolean).join("　")
    }),
  )
  section(
    "OpenAPI 数据结构",
    data.schemas.map((schema) => status[schema.status] + " " + code(schema.name)),
  )
  section(
    "实验开关",
    data.switches.map((item) => `${status[item.status]} ${code(item.name)}　${item.after ?? item.before}`),
  )
  if (data.switches.length) lines.push("", "开关移除也可能表示功能已默认开启。")

  if (data.models.length) {
    lines.push("", "## 模型目录", "", "按来源分别统计模型 ID。这里只比较目录中的增删，完整清单见 JSON 的 `models`。")
    for (const [source, groups] of Map.groupBy(data.models, (model) => model.source)) {
      const kind = source === "models.dev" ? "提供商" : "API"
      const count = (key: "added" | "removed") => groups.reduce((sum, group) => sum + group[key].length, 0)
      lines.push("", `### ${code(source)} · 新增 ${count("added")} 条，移除 ${count("removed")} 条`, "")
      const added = groups.filter((item) => item.status === "A")
      const removed = groups.filter((item) => item.status === "D")
      if (added.length) lines.push(`- 新增${kind}　${added.map((item) => code(item.group)).join("、")}`)
      if (removed.length) lines.push(`- 移除${kind}　${removed.map((item) => code(item.group)).join("、")}`)
      const sorted = groups.filter((item) => item.added.length).sort((a, b) => b.added.length - a.added.length)
      for (const item of sorted.slice(0, 8)) {
        const ids = item.added.slice(0, 5).map(code).join("、")
        lines.push(`- ${code(item.group)} 新增 ${item.added.length} 条　${ids}${item.added.length > 5 ? "…" : ""}`)
      }
      if (sorted.length > 8) lines.push(`- 另有 ${sorted.length - 8} 个${kind}新增了模型 ID。`)
    }
  }

  if (data.references.length) {
    lines.push("", "## 本地引用", "", "按变更前的接口路径、操作 ID 和已移除的开关名做文本匹配。请核对实际调用。")
    const groups = Map.groupBy(data.references, (ref) => ref.term)
    for (const [term, matches] of groups) {
      lines.push("", `### ${code(term)} · ${matches.length} 处`, "")
      for (const [file, refs] of Map.groupBy(matches, (ref) => ref.file)) {
        const numbers = refs.map((ref) => ref.line).join(", ")
        lines.push(`- [${code(file)}](../../${encodeURI(file)}#L${refs[0].line})　行 ${numbers}`)
      }
    }
  }
  section("依赖与补丁", [
    ...data.dependencies.map(
      (item) => `${code(item.file)}　${code(item.name)}　${code(item.before ?? "无")} → ${code(item.after ?? "无")}`,
    ),
    ...data.files
      .filter((file) => file.module === "patches")
      .map((file) => status[file.status] + " " + code(file.path)),
  ])
  section(
    "引擎新增源文件",
    data.files
      .filter((file) => file.status === "A" && file.scope === "engine" && file.path.includes("/src/"))
      .map((file) => code(file.path)),
  )
  lines.push(
    "",
    "## 模块文件统计",
    "",
    "| 范围 | 上游目录 | 新增 | 修改 | 移除 | 重命名 |",
    "| --- | --- | ---: | ---: | ---: | ---: |",
  )
  const modules = Map.groupBy(data.files, (file) => file.module)
  for (const area of Object.keys(labels)) {
    for (const [module, files] of modules) {
      if (scope(module) !== area) continue
      const counts = ["A", "MT", "D", "R"].map((types) => files.filter((file) => types.includes(file.status)).length)
      lines.push(`| ${labels[scope(module)]} | ${code(module)} | ${counts.join(" | ")} |`)
    }
  }
  return lines.join("\n") + "\n"
}

export function report(from: Revision, to: Revision, dryRun = false) {
  const data = collect(from, to)
  const { overview, features, review } = describe(data)
  console.log(`OpenCode ${from.tag} → ${to.tag} (${to.commit.slice(0, 10)})`)
  for (const line of overview) console.log(line)
  for (const line of review) console.warn(line)
  for (const item of features.filter((item) => item.area === "engine" || item.area === "mixed").slice(0, 5)) {
    console.log("  " + item.subject)
  }
  if (dryRun) return
  const folder = join(root, "dist/upstream")
  const name = `${from.tag}-to-${to.tag}` + (to.tag === "dev" ? "-" + to.commit.slice(0, 10) : "")
  const content = markdown(data, name)
  mkdirSync(folder, { recursive: true })
  writeFileSync(join(folder, name + ".json"), JSON.stringify(data, null, 2) + "\n")
  writeFileSync(join(folder, name + ".md"), content)
  console.log("差异报告 " + join(folder, name + ".md"))
}
