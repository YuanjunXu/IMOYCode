import { expect, test } from "bun:test"
import { execFileSync } from "node:child_process"
import { createHash } from "node:crypto"
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { dirname, join } from "node:path"
import type { Changes } from "../maintenance/upstream/changes"
import { root, temporary } from "../maintenance/workspace"

function save(dir: string, file: string, data: string | object) {
  const path = join(dir, file)
  mkdirSync(dirname(path), { recursive: true })
  writeFileSync(path, typeof data === "string" ? data : JSON.stringify(data) + "\n")
}

function repo(path: string) {
  mkdirSync(path, { recursive: true })
  const git = (...args: string[]) =>
    execFileSync(
      "git",
      [
        "-c",
        "user.name=Test",
        "-c",
        "user.email=test@example.local",
        "-c",
        "commit.gpgsign=false",
        "-c",
        "tag.gpgsign=false",
        ...args,
      ],
      { cwd: path, encoding: "utf8" },
    ).trim()
  git("init", "-q", "-b", "dev")
  git("config", "core.autocrlf", "false")
  return git
}

function setup(dir: string, nextDiscovery?: string) {
  const remote = join(dir, "remote")
  const source = join(dir, "source")
  const local = join(dir, "imoy")
  const git = repo(remote)
  const upstream = repo(source)
  upstream("remote", "add", "origin", remote)
  repo(local)
  save(local, "packages/product/loader.ts", readFileSync(join(root, "packages/product/loader.ts"), "utf8"))
  for (const file of [
    "upstream.ts",
    "engine.ts",
    "lib/upstream.ts",
    "maintenance/workspace.ts",
    "maintenance/upstream/changes.ts",
    "maintenance/upstream/report.ts",
  ]) {
    save(local, "script/" + file, readFileSync(join(root, "script", file), "utf8"))
  }
  const base = {
    LICENSE: "test\n",
    "packages/core/package.json": { version: "1.0.2" },
    "packages/core/flags.ts": 'const ui = ["no_project"]\n',
    "packages/core/src/models-dev/snapshot.txt": { current: { models: { old: {}, retained: {} } } },
    "packages/util/package.json": { version: "1.0.2" },
    "packages/util/src/legacy.ts": 'const app = "opencode"\n',
    "packages/util/src/global.ts": readFileSync(join(root, "engine/packages/util/src/global.ts"), "utf8"),
    "packages/util/src/global-roots.ts": "export function roots() {}\n",
    "packages/core/src/config/discovery.ts": 'const names = ["opencode.json", "opencode.jsonc", ".opencode"]\n',
  }
  for (const [file, text] of Object.entries(base)) {
    save(remote, file, text)
    save(local, "engine/" + file, text)
  }
  save(local, "engine/packages/util/src/legacy.ts", 'const app = "imoycode"\n')
  save(local, "engine/packages/core/flags.ts", 'const ui = ["home_memory", "no_project"]\n')
  const patch = (file: string, before: string, after: string) =>
    `--- a/${file}\n+++ b/${file}\n@@ -1 +1 @@\n-${before}\n+${after}\n`
  save(
    local,
    "engine/patches/legacy.patch",
    patch("packages/util/src/legacy.ts", 'const app = "opencode"', 'const app = "imoycode"'),
  )
  save(
    local,
    "engine/patches/v1.0.2/flags.patch",
    patch("packages/core/flags.ts", 'const ui = ["no_project"]', 'const ui = ["home_memory", "no_project"]'),
  )
  save(
    local,
    "engine/patches/flags.patch",
    patch("packages/core/flags.ts", 'const ui = ["side_threads"]', 'const ui = ["home_memory", "side_threads"]'),
  )
  const custom = ["packages/cli/src/main.ts", "packages/tui/src/main.tsx", "packages/desktop/crates/client.rs"]
  for (const file of custom) {
    save(remote, file, "upstream\n")
    save(local, file, "custom /api/old\n")
  }
  save(remote, "packages/schema/src/config/flag.ts", 'export const registry = { old: "Before" } as const')
  save(remote, "packages/protocol/openapi.json", { paths: { "/api/old": { get: { operationId: "old.get" } } } })
  git("add", ".")
  git("commit", "-qm", "base")
  git("tag", "v1.0.2")
  const entries = git("ls-tree", "-r", "HEAD", "--", "LICENSE", "packages/core", "packages/util")
    .split("\n")
    .map((line) => line.split("\t")[1] + "\t" + line.split(" ")[2].split("\t")[0])
  save(local, "engine/upstream.json", {
    repository: "https://example.local/opencode",
    tag: "v1.0.2",
    commit: git("rev-parse", "HEAD"),
    packages: ["core", "util"],
    patches: ["legacy", "flags"],
    patchesByTag: { "v1.0.10": ["flags"] },
    digest: createHash("sha256").update(entries.sort().join("\n")).digest("hex"),
  })
  save(remote, "packages/core/package.json", { version: "1.0.10", dependencies: { example: "1.2.3" } })
  if (nextDiscovery) save(remote, "packages/core/src/config/discovery.ts", nextDiscovery)
  save(remote, "packages/core/flags.ts", 'const ui = ["side_threads"]\n')
  save(remote, "packages/util/package.json", { version: "1.0.10" })
  save(remote, "packages/core/src/new.ts", "new\n")
  save(remote, "packages/core/src/models-dev/snapshot.txt", {
    current: { models: { new: {}, retained: { updated: true } } },
    extra: { models: { model: {} } },
  })
  save(remote, "packages/ai/src/providers/catalog/test.json", { messages: { demo: {} } })
  save(remote, "packages/new-module/src/new.ts", "new module\n")
  save(remote, "packages/schema/src/config/flag.ts", 'export const registry = { extra: "New" } as const')
  save(remote, "packages/protocol/openapi.json", { paths: { "/api/new": { post: { operationId: "new.post" } } } })
  save(
    remote,
    "CHANGELOG.md",
    "## v1.0.10\n### Highlights\n- Added search\n## v1.0.3\n### Highlights\n- Earlier\n## v1.0.2\n",
  )
  for (const file of custom) save(remote, file, "changed upstream\n")
  git("add", ".")
  git("commit", "-qm", "feat(core): new search")
  git("tag", "-a", "v1.0.10", "-m", "stable")
  save(remote, "packages/core/package.json", {
    version: "1.0.11",
    dependencies: { "@opencode/new-module": "workspace:*" },
  })
  git("commit", "-qam", "feat: add a workspace dependency")
  git("tag", "v1.0.11-beta.1")

  const run = (...args: string[]) =>
    execFileSync(process.execPath, args, {
      cwd: local,
      env: { ...process.env, IMOY_SOURCE: source, GIT_INDEX_FILE: join(local, "hook.index") },
      encoding: "utf8",
      stdio: "pipe",
    })
  const read = (file: string) => readFileSync(join(local, file), "utf8")
  return { local, read, run, custom, upstream, dev: git("rev-parse", "--short=10", "HEAD") }
}

test("上游报告按数值选择正式标签，区分跨端功能和开发分支", async () => {
  await temporary(async (dir) => {
    const { local, read, run, custom, dev, upstream } = setup(dir)
    const pin = read("engine/upstream.json")
    run("script/upstream.ts", "--fetch")
    const name = "dist/upstream/v1.0.2-to-v1.0.10"
    const data: Changes = JSON.parse(read(name + ".json"))
    expect(data.commits.map((item) => item.area)).toEqual(["mixed"])
    expect(data.releases.map((item) => item.tag)).toEqual(["v1.0.10", "v1.0.3"])
    expect(data.addedModules).toEqual(["packages/ai", "packages/new-module"])
    expect(data.operations.map((item) => item.status)).toEqual(["D", "A"])
    expect(data.switches.map((item) => item.name)).toEqual(["extra", "old"])
    expect(data.references.map((item) => item.file).sort()).toEqual([...custom].sort())
    expect(data.dependencies[0].after).toBe("1.2.3")
    expect(data.models).toContainEqual({
      source: "models.dev",
      group: "current",
      status: "M",
      added: ["new"],
      removed: ["old"],
    })
    expect(data.models).toContainEqual({ source: "test", group: "messages", status: "A", added: ["demo"], removed: [] })
    expect(read(name + ".md")).toContain("新增提供商　`extra`")
    expect(read(name + ".md")).toContain("引擎与定制端同时变更")
    upstream("tag", "v99.0.0", "v1.0.2")
    expect(run("script/upstream.ts", "--fetch")).toContain("v1.0.2 → v1.0.10")
    expect(run("script/upstream.ts", "--fetch", "dev")).toContain("v1.0.2 → dev")
    expect(read(`dist/upstream/v1.0.2-to-dev-${dev}.md`)).toContain("清单外的工作区包")
    expect(run("script/upstream.ts", "v1.0.10", "--from", "v1.0.10")).toContain("无新增差异")
    expect(() => run("script/upstream.ts", "--from", "HEAD")).toThrow()
    expect(read("engine/upstream.json")).toBe(pin)
    expect(existsSync(join(local, "engine/packages/core/src/new.ts"))).toBe(false)
    for (const file of custom) expect(read(file)).toBe("custom /api/old\n")
  })
}, 60000)

test("引擎预演不写盘，更新前保存报告，更新仅触及清单内的引擎", async () => {
  await temporary(async (dir) => {
    const { local, read, run, custom } = setup(dir)
    save(local, "hook.index", "unchanged")
    expect(run("script/engine.ts", "update", "v1.0.2", "--dry-run")).toContain("引擎已是 v1.0.2")
    run("script/upstream.ts", "--fetch", "v1.0.2")
    run("script/upstream.ts", "--fetch", "--from", "v1.0.10")
    expect(() => run("script/engine.ts", "update", "dev")).toThrow()
    expect(() => run("script/engine.ts", "update", "v1.0.10", "--dryrun")).toThrow()
    expect(run("script/engine.ts", "update", "v1.0.10", "--dry-run")).toContain("可以应用引擎差异")
    expect(read("hook.index")).toBe("unchanged")
    expect(existsSync(join(local, "dist"))).toBe(false)
    expect(read("engine/packages/core/flags.ts")).toBe('const ui = ["home_memory", "no_project"]\n')
    expect(run("script/engine.ts", "update", "v1.0.10")).toContain("引擎已更新至 v1.0.10")
    expect(read("dist/upstream/v1.0.2-to-v1.0.10.md")).toContain("Added search")
    expect(JSON.parse(read("engine/upstream.json")).tag).toBe("v1.0.10")
    expect(read("engine/packages/core/src/new.ts")).toBe("new\n")
    expect(read("engine/packages/util/src/legacy.ts")).toContain('"opencode"')
    expect(read("engine/packages/core/flags.ts")).toBe('const ui = ["home_memory", "side_threads"]\n')
    expect(run("script/engine.ts", "check")).toContain("1 个产品补丁校验通过")
    expect(existsSync(join(local, "engine/packages/new-module"))).toBe(false)
    for (const file of custom) expect(read(file)).toBe("custom /api/old\n")
    expect(run("script/engine.ts", "update", "v1.0.2")).toContain("引擎已更新至 v1.0.2")
    expect(read("hook.index")).toBe("unchanged")
    expect(read("engine/packages/util/src/legacy.ts")).toContain('"imoycode"')
    expect(read("engine/packages/core/flags.ts")).toBe('const ui = ["home_memory", "no_project"]\n')
    expect(run("script/engine.ts", "check")).toContain("2 个产品补丁校验通过")
  })
}, 60000)

test("上游改动导致配置目录映射失效时，预演会指出文件并保持当前版本", async () => {
  await temporary(async (dir) => {
    const { read, run } = setup(dir, 'const names = ["settings.json"]\n')
    run("script/upstream.ts", "--fetch")
    const pin = read("engine/upstream.json")
    const file = "engine/packages/core/src/config/discovery.ts"
    const source = read(file)
    expect(() => run("script/engine.ts", "update", "v1.0.10", "--dry-run")).toThrow("路径适配 " + file)
    expect(read("engine/upstream.json")).toBe(pin)
    expect(read(file)).toBe(source)
  })
}, 60000)

test("未登记的改动、缺失或冲突的产品补丁会阻止升级", async () => {
  await temporary(async (dir) => {
    const { local, read, run } = setup(dir)
    run("script/upstream.ts", "--fetch")
    const pin = read("engine/upstream.json")
    const flags = read("engine/packages/core/flags.ts")
    save(local, "engine/LICENSE", "changed\n")
    expect(() => run("script/engine.ts", "check")).toThrow("引擎与固定版本不符")
    save(local, "engine/LICENSE", "test\n")
    save(local, "engine/packages/core/flags.ts", 'const ui = ["no_project"]\n')
    expect(() => run("script/engine.ts", "check")).toThrow("反向校验失败")
    save(local, "engine/packages/core/flags.ts", flags)
    save(local, "engine/patches/flags.patch", "")
    expect(() => run("script/engine.ts", "update", "v1.0.10", "--dry-run")).toThrow("应用失败")
    save(local, "engine/patches/flags.patch", read("engine/patches/v1.0.2/flags.patch"))
    expect(() => run("script/engine.ts", "update", "v1.0.10", "--dry-run")).toThrow("应用失败")
    expect(read("engine/upstream.json")).toBe(pin)
    expect(read("engine/packages/core/flags.ts")).toBe(flags)
    expect(existsSync(join(local, "engine/packages/core/src/new.ts"))).toBe(false)
  })
}, 60000)
