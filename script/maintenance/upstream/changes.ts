import { isDeepStrictEqual } from "node:util"
import ts from "typescript"
import pin from "../../../engine/upstream.json"
import { git, readGit, root, type Revision } from "../../lib/upstream"

const engine = new Set(["LICENSE", ...pin.packages.map((name) => "packages/" + name)])
const custom = new Set(["packages/cli", "packages/tui", "packages/desktop"])
const apiFile = "packages/protocol/openapi.json"
const flagFile = "packages/schema/src/config/flag.ts"
const snapshotFile = "packages/core/src/models-dev/snapshot.txt"

export function scope(module: string) {
  if (engine.has(module)) return "engine"
  if (custom.has(module)) return "custom"
  return "other"
}

function moduleOf(path: string) {
  const [dir, name] = path.split("/")
  if (name && ["packages", "services", "sdks"].includes(dir)) return dir + "/" + name
  return name || path === "LICENSE" ? dir : "."
}

function snapshot(commit: string) {
  const files = new Set(readGit("ls-tree", "-rz", "--name-only", commit).split("\0").filter(Boolean))
  const modules = new Set<string>()
  for (const file of files) {
    if (/^(packages|services|sdks)\/[^/]+\//.test(file)) modules.add(moduleOf(file))
  }
  return {
    modules,
    read: (file: string) => (files.has(file) ? readGit("show", `${commit}:${file}`) : undefined),
  }
}

function changedFiles(from: string, to: string) {
  const fields = readGit("diff", "--no-ext-diff", "--name-status", "-z", "--find-renames", from, to, "--").split("\0")
  const files = []
  for (let i = 0; fields[i]; ) {
    const status = fields[i++][0]
    const previous = status === "R" ? fields[i++] : undefined
    const path = fields[i++]
    const module = moduleOf(path)
    files.push({ status, path, previous, module, scope: scope(module) })
  }
  return files
}

function history(from: string, to: string) {
  const fields = readGit(
    "log",
    "--no-merges",
    "--no-show-signature",
    "--no-renames",
    "--name-only",
    "--format=%x00%H%x00%s",
    "-z",
    `${from}..${to}`,
    "--",
  ).split("\0")
  const commits = []
  // 每条记录以空字段开始，首个路径前有 Git 插入的换行。
  for (let i = 0; i < fields.length; ) {
    if (fields[i++] || !fields[i]) continue
    const hash = fields[i++]
    const subject = fields[i++]
    const modules = new Set<string>()
    while (fields[i]) modules.add(moduleOf(fields[i++].replace(/^\n/, "")))
    const feature = /^(feat|feature)(\([^)]+\))?!?:/i.test(subject)
    const areas = new Set([...modules].map(scope))
    const area = areas.has("engine")
      ? areas.has("custom")
        ? "mixed"
        : "engine"
      : areas.has("custom")
        ? "custom"
        : "other"
    commits.push({ hash, subject, feature, area, modules: [...modules].sort() })
  }
  return commits
}

function releases(changelog: string, from: string, to: string) {
  const notes = []
  for (const section of changelog.split(/^## /m)) {
    const tag = section.match(/^(v\d+\.\d+\.\d+)(?=\s|$)/)?.[1]
    if (!tag || Bun.semver.order(tag, from) <= 0 || (to !== "dev" && Bun.semver.order(tag, to) > 0)) continue
    const highlights: string[] = []
    const improvements: { module: string; text: string }[] = []
    let module = ""
    let group = ""
    for (const line of section.split(/\r?\n/)) {
      if (line.startsWith("### ")) {
        module = line.slice(4).trim()
        group = ""
      }
      if (line.startsWith("#### ")) group = line.slice(5).trim()
      if (!/^[-*] /.test(line)) continue
      const text = line.slice(2).replace(/\[([^\]]+)\]\([^)]+\)/g, "$1")
      if (module === "Highlights") highlights.push(text)
      else if (/^(Improvements|Features|New features)$/i.test(group)) improvements.push({ module, text })
    }
    notes.push({ tag, highlights, improvements })
  }
  return notes
}

type Change<T> = { name: string; status: string; before?: T; after?: T }

function diff<T>(a: Record<string, T>, b: Record<string, T>): Change<T>[] {
  return [...new Set([...Object.keys(a), ...Object.keys(b)])].sort().flatMap((name) => {
    const before = Object.hasOwn(a, name) ? a[name] : undefined
    const after = Object.hasOwn(b, name) ? b[name] : undefined
    if (isDeepStrictEqual(before, after)) return []
    const status = before === undefined ? "A" : after === undefined ? "D" : "M"
    return [{ name, status, before, after }]
  })
}

type Operation = { operationId?: string; summary?: string }

function openapi(text?: string) {
  const api = text ? JSON.parse(text) : { paths: {} }
  if (!api.paths) throw new Error("未找到 paths")
  const operations: Record<string, Operation> = {}
  for (const path of Object.keys(api.paths)) {
    for (const method of ["get", "post", "patch", "put", "delete", "head", "options", "trace"]) {
      const op = api.paths[path][method]
      if (op) operations[method.toUpperCase() + " " + path] = op
    }
  }
  return { operations, schemas: (api.components?.schemas ?? {}) as Record<string, unknown> }
}

function flags(text?: string): Record<string, string> {
  if (text === undefined) return {}
  // 只解析静态声明，避免执行上游脚本。
  const file = ts.createSourceFile(flagFile, text, ts.ScriptTarget.Latest)
  for (const node of file.statements) {
    if (!ts.isVariableStatement(node)) continue
    for (const declaration of node.declarationList.declarations) {
      if (!ts.isIdentifier(declaration.name) || declaration.name.text !== "registry") continue
      let value = declaration.initializer
      while (value && (ts.isAsExpression(value) || ts.isSatisfiesExpression(value))) value = value.expression
      if (!value || !ts.isObjectLiteralExpression(value)) break
      const result: Record<string, string> = {}
      for (const item of value.properties) {
        if (
          !ts.isPropertyAssignment(item) ||
          !(ts.isIdentifier(item.name) || ts.isStringLiteral(item.name)) ||
          !ts.isStringLiteralLike(item.initializer)
        )
          throw new Error("registry 含动态定义")
        result[item.name.text] = item.initializer.text
      }
      return result
    }
  }
  throw new Error("未找到 registry 静态声明")
}

function dependencies(text?: string) {
  const pkg = text ? JSON.parse(text) : {}
  const result: Record<string, string> = {}
  if (pkg.packageManager) result.packageManager = pkg.packageManager
  for (const key of [
    "dependencies",
    "optionalDependencies",
    "peerDependencies",
    "devDependencies",
    "catalog",
    "overrides",
    "patchedDependencies",
  ]) {
    const entries = key === "catalog" ? pkg.workspaces?.catalog : pkg[key]
    for (const [name, version] of Object.entries(entries ?? {})) {
      result[key + "/" + name] = typeof version === "string" ? version : JSON.stringify(version)
    }
  }
  return result
}

function catalog(text: string | undefined, snapshot: boolean) {
  const data = text === undefined ? {} : JSON.parse(text)
  const result = new Map<string, Set<string>>()
  for (const key of Object.keys(data)) {
    const models = snapshot ? data[key].models : data[key]
    if (!models || typeof models !== "object" || Array.isArray(models)) throw new Error("无法识别模型目录 " + key)
    result.set(key, new Set(Object.keys(models)))
  }
  return result
}

function references(terms: string[]) {
  const names = [...new Set(terms.filter((term) => term.length > 2 && !/[\r\n\0]/.test(term)))]
  if (!names.length) return []
  const args = [
    "grep",
    "--untracked",
    "--exclude-standard",
    "-I",
    "--no-color",
    "-n",
    "-z",
    "-F",
    "-w",
    "-o",
    "-f",
    "-",
    "--",
    "engine/src",
    "packages/cli/src",
    "packages/tui/src",
    ":(glob)packages/desktop/**/*.rs",
    ":(glob)packages/desktop/**/*.js",
    ":(glob)packages/desktop/**/*.ts",
    ":(glob)packages/desktop/**/*.tsx",
    "extensions/vscode/src",
  ]
  try {
    const matches = git(root, args, Buffer.from(names.join("\n") + "\n")).toString()
    return [...matches.matchAll(/([^\0]+)\0(\d+)\0([^\n]+)\n/g)].map(([, file, line, term]) => ({
      term,
      file,
      line: Number(line),
    }))
  } catch (error) {
    if ((error as { status: number }).status === 1) return []
    throw error
  }
}

export function collect(from: Revision, to: Revision) {
  const before = snapshot(from.commit)
  const after = snapshot(to.commit)
  const files = changedFiles(from.commit, to.commit)
  const paths = new Set(files.flatMap((file) => (file.previous ? [file.previous, file.path] : [file.path])))
  const warnings: string[] = []
  if (readGit("rev-parse", "--is-shallow-repository").trim() === "true") {
    warnings.push("上游为浅克隆，提交记录可能不完整。请结合两个版本的文件差异核对。")
  }
  function compare<T>(file: string, parse: (text?: string) => T, compare: (a: T, b: T) => void) {
    if (!paths.has(file)) return
    try {
      compare(parse(before.read(file)), parse(after.read(file)))
    } catch (error) {
      warnings.push(`请人工核对 ${file}，${(error as Error).message}`)
    }
  }
  const operations: { name: string; status: string; oldId?: string; id?: string; summary?: string }[] = []
  const schemas: { name: string; status: string }[] = []
  compare(apiFile, openapi, (a, b) => {
    for (const { name, status, before, after } of diff(a.operations, b.operations)) {
      operations.push({
        name,
        status,
        oldId: before?.operationId,
        id: after?.operationId,
        summary: (after ?? before)?.summary,
      })
    }
    for (const { name, status } of diff(a.schemas, b.schemas)) schemas.push({ name, status })
  })
  const switches: Change<string>[] = []
  compare(flagFile, flags, (a, b) => switches.push(...diff(a, b)))
  const packages: (Change<string> & { file: string })[] = []
  for (const file of ["package.json", ...pin.packages.map((name) => `packages/${name}/package.json`)]) {
    compare(file, dependencies, (a, b) => {
      for (const change of diff(a, b)) {
        packages.push({ file, ...change })
        const name = change.name.slice("dependencies/".length)
        if (
          file !== "package.json" &&
          change.name.startsWith("dependencies/") &&
          change.after?.startsWith("workspace:") &&
          !pin.packages.includes(name.replace(/^@opencode\//, ""))
        ) {
          warnings.push(`${file} 依赖清单外的工作区包 ${name}，请先核对引擎范围。`)
        }
      }
    })
  }
  const models: { source: string; group: string; added: string[]; removed: string[]; status: string }[] = []
  for (const file of paths) {
    const provider = file.match(/^packages\/ai\/src\/providers\/catalog\/([^/]+)\.json$/)?.[1]
    if (file !== snapshotFile && !provider) continue
    compare(
      file,
      (text) => catalog(text, file === snapshotFile),
      (a, b) => {
        for (const group of [...new Set([...a.keys(), ...b.keys()])].sort()) {
          const added = [...(b.get(group) ?? [])].filter((id) => !a.get(group)?.has(id)).sort()
          const removed = [...(a.get(group) ?? [])].filter((id) => !b.get(group)?.has(id)).sort()
          const status = !a.has(group) ? "A" : !b.has(group) ? "D" : "M"
          if (added.length || removed.length || status !== "M") {
            models.push({ source: provider ?? "models.dev", group, added, removed, status })
          }
        }
      },
    )
  }
  const terms = operations
    .filter((item) => item.status !== "A")
    .flatMap((item) => [item.name.split(" ")[1], item.oldId ?? ""])
  for (const item of switches) if (item.status === "D") terms.push(item.name)
  return {
    from,
    to,
    warnings,
    releases: releases(after.read("CHANGELOG.md") ?? "", from.tag, to.tag),
    addedModules: [...after.modules].filter((name) => !before.modules.has(name)),
    removedModules: [...before.modules].filter((name) => !after.modules.has(name)),
    operations,
    schemas,
    switches,
    models,
    dependencies: packages,
    references: references(terms),
    files,
    commits: history(from.commit, to.commit),
  }
}

export type Changes = ReturnType<typeof collect>
