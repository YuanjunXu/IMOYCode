import { createHash } from "node:crypto"
import { existsSync, readFileSync, writeFileSync } from "node:fs"
import { resolve } from "node:path"
import pin from "../engine/upstream.json"
import { git, pinned, release, root, upstream } from "./lib/upstream"

const paths = ["LICENSE", ...pin.packages.map((name) => "packages/" + name)]

function digest(entries: string[]) {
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

function localDigest() {
  const files = git(root, ["ls-files", "-z", "-co", "--exclude-standard", "--", "engine/LICENSE", "engine/packages"])
  return digest(
    files
      .toString()
      .split("\0")
      .filter((file) => file && existsSync(resolve(root, file)))
      .map((file) => {
        let bytes = readFileSync(resolve(root, file))
        // 校验前仅还原产品数据目录这一处补丁。
        if (file === "engine/packages/util/src/global.ts") {
          const source = bytes.toString()
          if (!source.includes('const app = "imoycode"')) throw new Error("缺少引擎目录补丁")
          bytes = Buffer.from(source.replace('const app = "imoycode"', 'const app = "opencode"'))
        }
        const blob = createHash("sha1")
          .update("blob " + bytes.length + "\0")
          .update(bytes)
          .digest("hex")
        return file.slice("engine/".length) + "\t" + blob
      }),
  )
}

async function update(tag: string) {
  const options = process.argv.slice(4)
  if (options.length > 1 || (options.length === 1 && options[0] !== "--dry-run")) {
    throw new Error("用法 bun run engine:update vX.Y.Z [--dry-run]")
  }
  const target = release(tag)
  const { commit } = target
  if (commit === pin.commit) return console.log("引擎已是 " + tag)
  const dryRun = options[0] === "--dry-run"
  const { report } = await import("./maintenance/upstream/report")
  report(pinned, target, dryRun)
  const tree = git(upstream, ["ls-tree", "-rz", commit, "--", ...paths])
  const entries = tree
    .toString()
    .split("\0")
    .filter(Boolean)
    .map((row) => {
      const [meta, file] = row.split("\t")
      if (!/^100(644|755) blob /.test(meta)) throw new Error("需要手动检查上游文件 " + file)
      return file + "\t" + meta.split(" ")[2]
    })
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
  const patch = git(upstream, ["diff", "--binary", "--no-ext-diff", "--no-renames", pin.commit, commit, "--", ...paths])
  const apply = ["apply", "--directory=engine", "--whitespace=nowarn"]
  git(root, [...apply, "--check"], patch)
  if (dryRun) return console.log("可以应用引擎差异 " + pin.tag + " → " + tag)
  const next = digest(entries)
  git(root, apply, patch)
  try {
    if (localDigest() !== next) throw new Error("更新后的引擎与上游内容不匹配")
    writeFileSync(
      resolve(root, "engine/upstream.json"),
      JSON.stringify({ ...pin, tag, commit, digest: next }, null, 2) + "\n",
    )
  } catch (error) {
    git(root, [...apply, "--reverse"], patch)
    throw error
  }
  console.log("引擎已更新至 " + tag + "，请核对依赖版本后运行 bun install 和 bun run engine:smoke")
}

if (localDigest() !== pin.digest) throw new Error("引擎与固定版本不符，请先核对 engine/packages 中的改动")
console.log("OpenCode " + pin.tag + " · " + pin.packages.length + " 个引擎包校验通过")
if (process.argv[2] === "update") await update(process.argv[3] ?? "")
