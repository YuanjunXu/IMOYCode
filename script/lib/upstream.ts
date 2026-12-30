import { execFileSync } from "node:child_process"
import { resolve } from "node:path"
import pin from "../../engine/upstream.json"

export const root = resolve(import.meta.dir, "../..")
export const upstream = resolve(process.env.IMOY_SOURCE ?? resolve(root, "../opencode"))
const stable = /^v\d+\.\d+\.\d+$/
export const pinned = { tag: pin.tag, commit: pin.commit }
export type Revision = typeof pinned

export function git(cwd: string, args: string[], input?: Buffer) {
  // Git 钩子可能指定外部索引，临时仓库和上游必须使用各自的索引。
  const env = { ...process.env }
  for (const name of ["GIT_DIR", "GIT_WORK_TREE", "GIT_COMMON_DIR", "GIT_INDEX_FILE", "GIT_OBJECT_DIRECTORY"]) {
    delete env[name]
  }
  return execFileSync("git", args, { cwd, input, env, maxBuffer: 256 * 1024 * 1024, stdio: "pipe" })
}

export function readGit(...args: string[]) {
  return git(upstream, args).toString()
}

function checkTag(tag: string) {
  if (!stable.test(tag)) throw new Error("请指定 OpenCode 正式版本标签，例如 v2.6.7")
}

export function release(tag: string): Revision {
  checkTag(tag)
  try {
    return { tag, commit: readGit("rev-parse", "--verify", "refs/tags/" + tag + "^{commit}").trim() }
  } catch {
    throw new Error(`在 ${upstream} 中找不到 ${tag}，请检查 IMOY_SOURCE 或运行 bun run upstream:check`)
  }
}

function latest(tags: string[]) {
  const first = tags.filter((tag) => stable.test(tag)).sort((a, b) => Bun.semver.order(b, a))[0]
  if (!first) throw new Error("没有可比较的正式标签，请检查上游仓库或运行 bun run upstream:check")
  return first
}

export function fetchTarget(tag?: string, from?: string) {
  if (tag !== undefined && tag !== "dev") checkTag(tag)
  if (from !== undefined) checkTag(from)
  // 仅用 origin 的正式标签选版本，忽略本机私有标签。
  const selected =
    tag ??
    latest(
      readGit("ls-remote", "--tags", "--refs", "origin", "refs/tags/v*")
        .trim()
        .split("\n")
        .map((line) => line.split("\trefs/tags/")[1]),
    )
  const ref = (version: string) => `refs/tags/${version}:refs/tags/${version}`
  const refs = new Set([selected === "dev" ? "refs/heads/dev:refs/remotes/origin/dev" : ref(selected)])
  if (from) refs.add(ref(from))
  else if (!readGit("rev-list", "--no-walk", "--ignore-missing", pinned.commit).trim()) refs.add(ref(pinned.tag))
  readGit("fetch", "--atomic", "--no-tags", "--no-recurse-submodules", "origin", ...refs)
  return selected
}

export function target(tag?: string): Revision {
  if (tag === "dev") {
    const refs = ["refs/remotes/origin/dev", "refs/heads/dev"]
    const lines = readGit("for-each-ref", "--format=%(refname) %(objectname)", ...refs).split("\n")
    for (const ref of refs) {
      const line = lines.find((entry) => entry.startsWith(ref + " "))
      if (line) return { tag, commit: line.slice(ref.length + 1).trim() }
    }
    throw new Error("找不到上游 dev 分支，请运行 bun run upstream:check dev")
  }
  return release(tag ?? latest(readGit("tag", "--list", "v[0-9]*").split("\n")))
}
