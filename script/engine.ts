import { createHash } from "node:crypto"
import { existsSync, readFileSync, renameSync, writeFileSync } from "node:fs"
import { resolve } from "node:path"
import pin from "../engine/upstream.json"
import { checkProductPaths } from "../packages/product/loader"
import { git, pinned, release, root, upstream } from "./lib/upstream"
import { temporary } from "./maintenance/workspace"

const paths = ["LICENSE", ...pin.packages.map((name) => "packages/" + name)]
const engine = resolve(root, "engine")
const diff = ["diff", "--binary", "--no-ext-diff", "--no-renames"]

function patchesFor(tag: string) {
  const versions: Record<string, readonly string[]> = pin.patchesByTag ?? {}
  const names = versions[tag] ?? pin.patches
  if (!Array.isArray(names) || names.some((name) => typeof name !== "string" || !/^[a-z0-9-]+$/.test(name))) {
    throw new Error(`${tag} 的产品补丁清单无效`)
  }
  if (new Set(names).size !== names.length) throw new Error(`${tag} 产品补丁重复登记`)
  return names
}

function digest(tree: Buffer) {
  const entries = tree
    .toString()
    .split("\0")
    .filter(Boolean)
    .map((row) => {
      const [meta, file] = row.split("\t")
      if (!/^100(644|755) blob /.test(meta) || !paths.some((base) => file === base || file.startsWith(base + "/"))) {
        throw new Error("需要手动检查引擎文件 " + file)
      }
      return file + "\t" + meta.split(" ")[2]
    })
  return createHash("sha256").update(entries.sort().join("\n")).digest("hex")
}

function checkProcessDaemon(commit: string) {
  const read = (file: string) => git(upstream, ["show", commit + ":packages/" + file]).toString()
  const cargo = Bun.TOML.parse(read("process-daemon/Cargo.toml")) as { package?: { name: string; version: string } }
  const npm = JSON.parse(read("process-daemon/npm/package.json"))
  const version = JSON.parse(read("core/package.json")).dependencies?.["@opencode/pty"]
  if (cargo.package?.name !== "opencode-pty" || npm.name !== "@opencode/pty") {
    throw new Error("上游 process-daemon 包名已变化")
  }
  if (!version || cargo.package.version !== version || npm.version !== version) {
    throw new Error("process-daemon 的 Cargo、npm 和 Core 依赖版本不一致")
  }
}

// 在独立索引和对象库中还原上游、试装补丁，不改动工作区和暂存区。
function stage(dir: string) {
  git(dir, ["init", "-q"])
  const db = resolve(dir, ".git")
  const objects = git(root, ["rev-parse", "--path-format=absolute", "--git-path", "objects"])
  writeFileSync(resolve(db, "objects/info/alternates"), objects)
  const run = (args: string[], input?: Buffer) =>
    git(engine, ["--git-dir=" + db, "--work-tree=.", "-c", "core.autocrlf=false", ...args], input)
  const tree = () => run(["write-tree"]).toString().trim()
  const checkPaths = (id: string) => checkProductPaths((file) => run(["show", id + ":" + file]).toString())
  const check = (expected: string) => {
    if (digest(run(["ls-tree", "-rz", tree()])) !== expected) {
      throw new Error("引擎与固定版本不符，请先核对 engine/packages 中的改动")
    }
  }
  const apply = (patch: Buffer, reverse = false) => {
    if (patch.length) run(["apply", "--cached", "--whitespace=nowarn", ...(reverse ? ["--reverse"] : [])], patch)
  }
  const product = (tag: string, reverse = false) => {
    const names = patchesFor(tag)
    for (const name of reverse ? names.toReversed() : names) {
      const file = name + ".patch"
      const variant = resolve(engine, "patches", tag, file)
      const path = existsSync(variant) ? variant : resolve(engine, "patches", file)
      try {
        const patch = readFileSync(path)
        if (!patch.length) throw new Error("产品补丁为空")
        apply(patch, reverse)
      } catch (cause) {
        throw new Error(`${tag} 产品补丁 ${file} ${reverse ? "反向校验" : "应用"}失败`, { cause })
      }
    }
  }
  const verify = (tag: string, expected: string) => {
    const files = git(engine, ["ls-files", "-z", "-co", "--exclude-standard", "--", "LICENSE", "packages"])
    run(["read-tree", "--empty"])
    run(["update-index", "--add", "--remove", "-z", "--stdin"], files)
    const before = tree()
    product(tag, true)
    check(expected)
    checkPaths(before)
    return before
  }
  const transition = (before: string, patch: Buffer, tag: string, expected: string) => {
    apply(patch)
    check(expected)
    product(tag)
    const after = tree()
    digest(run(["ls-tree", "-rz", after]))
    checkPaths(after)
    product(tag, true)
    check(expected)
    return run([...diff, before, after])
  }
  return { verify, transition }
}

async function update(tag: string, index: ReturnType<typeof stage>, before: string, dir: string) {
  const options = process.argv.slice(4)
  if (options.length > 1 || (options.length === 1 && options[0] !== "--dry-run")) {
    throw new Error("用法 bun run engine:update vX.Y.Z [--dry-run]")
  }
  if (tag === pin.tag) return console.log("引擎已是 " + tag)
  const target = release(tag)
  const { commit } = target
  if (commit === pin.commit) return console.log("引擎已是 " + tag)
  const dryRun = options[0] === "--dry-run"
  const { report } = await import("./maintenance/upstream/report")
  report(pinned, target, dryRun)
  const next = digest(git(upstream, ["ls-tree", "-rz", commit, "--", ...paths]))
  for (const name of pin.packages) {
    if (name === "process-daemon") {
      checkProcessDaemon(commit)
      continue
    }
    const pkg = JSON.parse(git(upstream, ["show", commit + ":packages/" + name + "/package.json"]).toString())
    if ("v" + pkg.version !== tag) throw new Error("上游包版本不匹配 " + name)
    for (const [dep, range] of Object.entries(pkg.dependencies ?? {})) {
      if (range === "workspace:*" && !pin.packages.includes(dep.replace(/^@opencode\//, ""))) {
        throw new Error("需要纳入新引擎依赖 " + dep)
      }
    }
  }
  const upstreamDiff = git(upstream, [...diff, pin.commit, commit, "--", ...paths])
  const patch = index.transition(before, upstreamDiff, tag, next)
  const apply = ["apply", "--directory=engine", "--whitespace=nowarn"]
  if (patch.length) git(root, [...apply, "--check"], patch)
  if (dryRun) return console.log("可以应用引擎差异 " + pin.tag + " → " + tag)
  const manifest = resolve(dir, "upstream.json")
  writeFileSync(manifest, JSON.stringify({ ...pin, tag, commit, digest: next }, null, 2) + "\n")
  if (patch.length) git(root, apply, patch)
  try {
    index.verify(tag, next)
    renameSync(manifest, resolve(engine, "upstream.json"))
  } catch (error) {
    if (patch.length) git(root, [...apply, "--reverse"], patch)
    throw error
  }
  console.log("引擎已更新至 " + tag + "，请核对依赖版本后运行 bun install 和 bun run engine:smoke")
}

await temporary(async (dir) => {
  const index = stage(dir)
  const before = index.verify(pin.tag, pin.digest)
  console.log(`OpenCode ${pin.tag} · ${pin.packages.length} 个引擎包、${patchesFor(pin.tag).length} 个产品补丁校验通过`)
  if (process.argv[2] === "update") await update(process.argv[3] ?? "", index, before, dir)
})
