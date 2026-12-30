import { describe, expect, test } from "bun:test"
import fs from "node:fs/promises"
import os from "node:os"
import path from "node:path"
import { renderHelp } from "./fixture/help"

describe("debug paths command", () => {
  test("is included in troubleshooting help", async () => {
    const [debug, paths] = await Promise.all([
      renderHelp(["debug", "--help"]),
      renderHelp(["debug", "paths", "--help"]),
    ])

    expect(debug.exitCode).toBe(0)
    expect(debug.stdout).toContain("paths")
    expect(debug.stdout).toContain("Show global paths (data, config, cache, state)")
    expect(paths.exitCode).toBe(0)
    expect(paths.stdout).toContain("imoy debug paths [flags]")
  })

  test("stores sessions under .imoy by default and honors IMOY_HOME and IMOY_DB", async () => {
    const root = await fs.mkdtemp(path.join(os.tmpdir(), "imoy paths-"))
    try {
      const env = { IMOY_TEST_HOME: root, IMOY_HOME: "", IMOY_DATA_DIR: "", XDG_DATA_HOME: "" }
      const db = async (extra: Record<string, string> = {}) => {
        const result = await cli(["debug", "paths", "db"], { ...env, ...extra })
        expect(result.exitCode, result.stderr).toBe(0)
        return result.stdout.trim()
      }
      expect(await db()).toBe(path.join(root, ".imoy", "data", "imoy-local.db"))
      const home = path.join(root, "custom")
      expect(await db({ IMOY_HOME: home, XDG_DATA_HOME: root })).toBe(path.join(home, "data", "imoy-local.db"))
      expect(await db({ IMOY_DB: "example.db" })).toBe(path.join(root, ".imoy", "data", "example.db"))
      expect(await db({ IMOY_DB: ":memory:" })).toBe(":memory:")
      expect(await db({ IMOY_DISABLE_CHANNEL_DB: "1" })).toBe(path.join(root, ".imoy", "data", "imoy.db"))
    } finally {
      await fs.rm(root, { recursive: true, force: true })
    }
  })

  test("prints resolved global paths without starting a server", async () => {
    const root = await fs.mkdtemp(path.join(os.tmpdir(), "imoy-debug-paths-"))

    try {
      const result = await cli(["debug", "paths"], {
        IMOY_TEST_HOME: root,
        IMOY_HOME: "",
        XDG_DATA_HOME: path.join(root, "data"),
        XDG_CONFIG_HOME: path.join(root, "config"),
        XDG_CACHE_HOME: path.join(root, "cache"),
        XDG_STATE_HOME: path.join(root, "state"),
      })
      const paths = Object.fromEntries(
        result.stdout
          .trim()
          .split("\n")
          .map((line) => line.trim().split(/\s+/, 2)),
      )

      expect({ exitCode: result.exitCode, stderr: result.stderr }).toEqual({ exitCode: 0, stderr: "" })
      expect(paths).toMatchObject({
        home: root,
        data: path.join(root, "data", "imoy"),
        config: path.join(root, "config", "imoy"),
        cache: path.join(root, "cache", "imoy"),
        state: path.join(root, "state", "imoy"),
        bin: path.join(root, ".imoy", "bin"),
        log: path.join(root, ".imoy", "logs"),
        repos: path.join(root, "data", "imoy", "repos"),
      })
      expect(paths.tmp).toBeTruthy()
      expect(await Bun.file(path.join(root, "state", "imoy", "service-local.json")).exists()).toBe(false)
    } finally {
      await fs.rm(root, { recursive: true, force: true })
    }
  })
})

async function cli(args: string[], env?: Record<string, string>) {
  const child = Bun.spawn([process.execPath, "run", path.join(import.meta.dir, "../src/index.ts"), ...args], {
    cwd: path.join(import.meta.dir, ".."),
    env: { ...Object.fromEntries(Object.entries(process.env).filter(([name]) => !name.startsWith("IMOY_"))), ...env },
    stdout: "pipe",
    stderr: "pipe",
  })
  const [stdout, stderr, exitCode] = await Promise.all([
    new Response(child.stdout).text(),
    new Response(child.stderr).text(),
    child.exited,
  ])
  return { stdout, stderr, exitCode }
}
