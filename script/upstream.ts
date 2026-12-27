import { parseArgs } from "node:util"
import { fetchTarget, pinned, release, target, upstream } from "./lib/upstream"

const usage = `bun run upstream:check [vX.Y.Z | dev] [--from vX.Y.Z]  从 origin 获取上游版本并比较
bun run upstream:diff  [vX.Y.Z | dev] [--from vX.Y.Z]  只读取已有 Git 对象
默认比较固定引擎和最新正式标签。dev 仅供预览。报告保存在 dist/upstream/。`

async function main() {
  const { values, positionals } = parseArgs({
    args: process.argv.slice(2),
    allowPositionals: true,
    options: { fetch: { type: "boolean" }, from: { type: "string" }, help: { type: "boolean", short: "h" } },
  })
  if (values.help) return console.log(usage)
  if (positionals.length > 1) throw new Error(usage)
  const [tag] = positionals
  console.log("OpenCode 源仓库 " + upstream)
  const selected = values.fetch ? fetchTarget(tag, values.from) : tag
  const from = values.from === undefined ? pinned : release(values.from)
  const to = target(selected)
  if (!tag && Bun.semver.order(to.tag, from.tag) < 0) {
    throw new Error(`最高正式标签 ${to.tag} 早于基准 ${from.tag}，请检查上游仓库和标签`)
  }
  if (from.commit === to.commit) return console.log(`基准 ${from.tag} 与 ${to.tag} 指向同一提交，无新增差异。`)
  const { report } = await import("./maintenance/upstream/report")
  report(from, to)
}

main().catch((error) => {
  console.error(error.message)
  process.exitCode = 1
})
