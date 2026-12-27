import { existsSync, readFileSync, unlinkSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import semver from "semver"
import { root, runBun } from "./workspace"

export interface Manifest {
  workspaces: { packages: string[]; catalog: Record<string, string> }
  dependencies?: Record<string, string>
  devDependencies?: Record<string, string>
  overrides: Record<string, string>
  patchedDependencies: Record<string, string>
}

export const manifest: Manifest = JSON.parse(readFileSync(join(root, "package.json"), "utf8"))

export function argumentsFor(name: string, snapshotAllowed = false) {
  const args = process.argv.slice(2)
  const usage = `bun run upgrade:${name} --check | ${snapshotAllowed ? "[--snapshot] " : ""}<version> [--dry-run]`
  if (args.length === 1 && ["-h", "--help"].includes(args[0])) {
    console.log(usage)
    process.exit(0)
  }
  if (args.length === 1 && args[0] === "--check") return { check: true } as const
  const dryRun = args.includes("--dry-run")
  const snapshot = snapshotAllowed && args.some((a) => a === "--snapshot" || a.startsWith("--snapshot="))
  const values = args.filter((a) => a !== "--dry-run" && a !== "--snapshot")
  const raw = values[0]?.replace(/^--snapshot=/, "").replace(/^v/, "")
  if (
    values.length !== 1 ||
    !raw ||
    semver.valid(raw) !== raw ||
    (!snapshotAllowed && args.some((a) => a.startsWith("--snapshot")))
  ) {
    throw new Error(usage)
  }
  return { check: false, version: raw, snapshot, dryRun } as const
}

export function lockVersions(names: readonly string[], version: string, platforms = false) {
  const lock = Bun.JSONC.parse(readFileSync(join(root, "bun.lock"), "utf8")) as { packages: Record<string, [string]> }
  const required = new Set(names)
  for (const [entry] of Object.values(lock.packages)) {
    const pos = entry.lastIndexOf("@")
    const name = entry.slice(0, pos)
    if (!names.includes(name) && !(platforms && name.startsWith("@opentui/core-"))) continue
    if (entry.slice(pos + 1) !== version) throw new Error("锁文件版本不一致 " + entry)
    required.delete(name)
  }
  if (required.size) throw new Error("锁文件缺少 " + [...required].join(", "))
}

export function jsonText(data: unknown) {
  return JSON.stringify(data, null, 2) + "\n"
}

export async function install(changes: Map<string, string | undefined>, verify: () => Promise<void>) {
  const original = new Map<string, Buffer | undefined>()
  for (const file of [...changes.keys(), "bun.lock"]) {
    const path = join(root, file)
    original.set(file, existsSync(path) ? readFileSync(path) : undefined)
  }

  function save(file: string, data?: string | Buffer) {
    const path = join(root, file)
    if (data !== undefined) writeFileSync(path, data)
    else if (existsSync(path)) unlinkSync(path)
  }

  try {
    for (const [file, text] of changes) save(file, text)
    runBun(root, "install")
    await verify()
  } catch (error) {
    for (const [file, data] of original) save(file, data)
    console.error("升级失败，已恢复原清单、锁文件和补丁。")
    runBun(root, "install", "--frozen-lockfile")
    throw error
  }
}
