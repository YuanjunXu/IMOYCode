#!/usr/bin/env bun
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { argumentsFor, install, jsonText, lockVersions, manifest, type Manifest } from "./dependencies"
import { root } from "./workspace"

const args = argumentsFor("opentui", true)
const keys = ["@opentui/core", "@opentui/keymap", "@opentui/solid"]
const version = args.check ? manifest.workspaces.catalog[keys[0]] : args.version

function verify() {
  for (const key of keys) {
    const target = manifest.overrides[key]
    if (manifest.workspaces.catalog[key] !== version || (target !== "catalog:" && target !== version)) {
      throw new Error("工作区 OpenTUI 依赖不一致 " + key)
    }
  }
  lockVersions(keys, version, true)
  console.log("OpenTUI 依赖与平台包版本一致 " + version)
}

if (args.check) {
  verify()
} else {
  const changes = new Map<string, string>()
  const packages = ["package.json"]
  for (const pattern of manifest.workspaces.packages) {
    if (pattern === "engine" || pattern.startsWith("engine/")) continue
    packages.push(...new Bun.Glob(pattern + "/package.json").scanSync({ cwd: root }))
  }

  for (const file of packages) {
    const pkg: Manifest = file === "package.json" ? manifest : JSON.parse(readFileSync(join(root, file), "utf8"))
    const before = jsonText(pkg)
    for (const key of keys) {
      if (file === "package.json") {
        pkg.workspaces.catalog[key] = version
        pkg.overrides[key] = args.snapshot ? version : "catalog:"
      }
      // 插件的 peerDependencies 表达兼容范围，保持原值。
      for (const deps of [pkg.dependencies, pkg.devDependencies]) {
        const cur = deps?.[key]
        if (!deps || !cur || cur === "catalog:" || cur.startsWith("workspace:")) continue
        const prefix = args.snapshot ? "" : (cur.match(/^(>=|\^|~)/)?.[0] ?? "")
        deps[key] = prefix + version
      }
    }
    if (before !== jsonText(pkg)) changes.set(file, jsonText(pkg))
  }
  console.log(`OpenTUI ${version}，需调整 ${changes.size} 个清单`, ...changes.keys())
  if (changes.size === 0) verify()
  else if (!args.dryRun) await install(changes, async () => verify())
}
