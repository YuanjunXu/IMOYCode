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

function setup(dir: string) {
  const remote = join(dir, "remote")
  const source = join(dir, "source")
  const local = join(dir, "imoy")
  const git = repo(remote)
  const upstream = repo(source)
  upstream("remote", "add", "origin", remote)
  repo(local)
  for (const file of [
    "upstream.ts",
    "engine.ts",
    "lib/upstream.ts",
    "maintenance/upstream/changes.ts",
    "maintenance/upstream/report.ts",
  ]) {
    save(local, "script/" + file, readFileSync(join(root, "script", file), "utf8"))
  }
  const base = {
    LICENSE: "test\n",
    "packages/core/package.json": { version: "1.0.2" },
    "packages/core/src/models-dev/snapshot.txt": { current: { models: { old: {}, retained: {} } } },
    "packages/util/package.json": { version: "1.0.2" },
    "packages/util/src/global.ts": 'const app = "opencode"\n',
  }
  for (const [file, text] of Object.entries(base)) {
    save(remote, file, text)
    save(local, "engine/" + file, typeof text === "string" ? text.replace("opencode", "imoycode") : text)
  }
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
    digest: createHash("sha256").update(entries.sort().join("\n")).digest("hex"),
  })
  save(remote, "packages/core/package.json", { version: "1.0.10", dependencies: { example: "1.2.3" } })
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
      env: { ...process.env, IMOY_SOURCE: source },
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
    run("script/upstream.ts", "--fetch", "--from", "v1.0.10")
    expect(() => run("script/engine.ts", "update", "dev")).toThrow()
    expect(() => run("script/engine.ts", "update", "v1.0.10", "--dryrun")).toThrow()
    expect(run("script/engine.ts", "update", "v1.0.10", "--dry-run")).toContain("可以应用引擎差异")
    expect(existsSync(join(local, "dist"))).toBe(false)
    expect(run("script/engine.ts", "update", "v1.0.10")).toContain("引擎已更新至 v1.0.10")
    expect(read("dist/upstream/v1.0.2-to-v1.0.10.md")).toContain("Added search")
    expect(JSON.parse(read("engine/upstream.json")).tag).toBe("v1.0.10")
    expect(read("engine/packages/core/src/new.ts")).toBe("new\n")
    expect(read("engine/packages/util/src/global.ts")).toContain('"imoycode"')
    expect(run("script/engine.ts", "check")).toContain("校验通过")
    expect(existsSync(join(local, "engine/packages/new-module"))).toBe(false)
    for (const file of custom) expect(read(file)).toBe("custom /api/old\n")
  })
}, 60000)
