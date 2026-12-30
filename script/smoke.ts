import assert from "node:assert/strict"
import { mkdtemp, mkdir, readFile, rm, writeFile } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join, resolve } from "node:path"
import type { FlagPatch } from "@imoycode/engine/flag"

const root = await mkdtemp(join(tmpdir(), "imoy-"))
const project = join(root, "project")
try {
  await mkdir(project)
  for (const key of Object.keys(process.env)) {
    if (key.startsWith("IMOY_") || /^XDG_(DATA|CONFIG|STATE|CACHE)_HOME$/.test(key)) delete process.env[key]
  }
  process.env.IMOY_TEST_HOME = root
  process.env.IMOY_DISABLE_MODELS_FETCH = "1"
  process.env.IMOY_DISABLE_PROJECT_CONFIG = "1"
  const { openEngine } = await import("@imoycode/engine")
  const { updateFlags } = await import("@imoycode/engine/flag")
  const prompt = await import("../engine/packages/core/src/session/system-prompt")
  const optimize = await import("../engine/packages/core/src/plugin/optimize")
  const skill = await import("../engine/packages/core/src/plugin/skill")
  const api = await import("../engine/packages/core/src/plugin/skill/opencode/api")
  const image = await import("../engine/packages/core/src/tool/plugin/image-generate")
  assert.match(image.description, /`tools\.generate_image` inside `execute`/)
  assert.match(image.description, /pending image request/)
  const base = prompt.make(["shell"])
  for (const id of [
    "generic",
    "gpt",
    "gpt-6.2",
    "gpt-astra",
    "gpt-astra-latest",
    "trinity",
    "claude",
    "kimi",
    "muse",
    "muse-ember",
  ]) {
    const text = optimize.apply(base, { id }, ["shell"])
    assert.match(text, /^You are (?:an AI agent running in )?IMOY\b/, id)
    assert.doesNotMatch(text, /OpenCode|OPENCODE_TOOL_GUIDANCE/, id)
  }
  assert.match(skill.OpencodeDescription, /about IMOY itself/)
  assert.match(skill.OpencodeContent, /~\/\.imoy\/config\/imoy\.json/)
  assert.match(skill.ReportContent, /YuanjunXu\/IMOYCode/)
  assert.match(api.files["api.md"], /^# IMOY HTTP API/)
  assert.match(api.files["api.md"], /opencode:\/\/\/api\//)
  assert.match(api.files["api/session/index.md"], /Opaque to IMOY/)
  assert.match(api.files["api/usage.md"], /OpenCode Go/)

  const directory = join(root, ".imoy", "config")
  const config = join(directory, "imoy.jsonc")
  await mkdir(directory, { recursive: true })
  await writeFile(config, '{\n  // keep\n  "experimental": { "subagent_depth": 2, "all_flags": true }\n}\n')
  const sdk = await openEngine({
    config: { directory, project: true, claude: false },
    models: { fetch: false },
    fs: { filewatcher: false },
    fetch: async () => new Response(null, { status: 403 }),
  })
  const title = "IMOY " + crypto.randomUUID()
  try {
    const flags = async () => (await sdk.experimental.flag.get({ location: { directory: project } })).data
    const update = async (experimental: FlagPatch) => {
      await updateFlags(sdk, experimental)
      return flags()
    }
    const defaults = await flags()
    assert.equal(defaults.side_threads, false)
    assert.equal(defaults.tool_updates, false)
    const first = await update({ home_memory: false, mcp_apps: true, side_threads: true })
    assert.equal(first.home_memory, false)
    assert.equal(first.mcp_apps, true)
    assert.equal(first.side_threads, true)
    assert.equal(first.tool_updates, false)
    const second = await update({ mcp_apps: false, tool_updates: true })
    assert.equal(second.home_memory, false)
    assert.equal(second.mcp_apps, false)
    assert.equal(second.side_threads, true)
    assert.equal(second.tool_updates, true)
    const disabled = await update({ home_memory: true, side_threads: false })
    assert.equal(disabled.home_memory, true)
    assert.equal(disabled.side_threads, false)
    assert.equal(disabled.tool_updates, true)
    assert.equal((await update({ tool_updates: false })).tool_updates, false)
    const saved = await readFile(config, "utf8")
    assert.match(saved, /"side_threads":\s*false/)
    assert.match(saved, /"tool_updates":\s*false/)
    const cleared = await update({ home_memory: null, mcp_apps: null, side_threads: null, tool_updates: null })
    assert.deepEqual(cleared, defaults)
    const text = await readFile(config, "utf8")
    assert.match(text, /\/\/ keep/)
    assert.match(text, /"subagent_depth": 2/)
    assert.doesNotMatch(text, /home_memory|mcp_apps|side_threads|tool_updates/)
    const session = await sdk.sessions.create({ location: { directory: project }, title })
    assert.equal((await sdk.sessions.get({ sessionID: session.id })).title, title)
    const side = (sessionID: string) => sdk.experimental.session.side.create({ sessionID, question: "What changed?" })
    await assert.rejects(side(session.id), { _tag: "InvalidRequestError", kind: "side_threads_disabled" })
    const other = join(root, "opt-in")
    await mkdir(other)
    await writeFile(join(other, "imoy.json"), JSON.stringify({ experimental: { side_threads: true } }))
    const enabled = await sdk.sessions.create({ location: { directory: other } })
    await assert.rejects(side(enabled.id), { _tag: "InvalidRequestError", kind: "empty_session" })
    await sdk.sessions.remove({ sessionID: enabled.id })
  } finally {
    await sdk.close()
  }
  const binary = process.argv[2]
  const source = resolve(import.meta.dir, "../packages/cli")
  const command = binary
    ? [resolve(binary)]
    : [process.execPath, "--preload", Bun.resolveSync("@opentui/solid/preload", source), join(source, "src/index.ts")]
  const env = { ...process.env }
  const db = Bun.spawnSync([...command, "debug", "paths", "db"], { cwd: project, env })
  assert.equal(db.exitCode, 0, db.stderr.toString())
  assert.equal(db.stdout.toString().trim(), join(root, ".imoy", "data", "imoy-local.db"))
  const cli = Bun.spawn([...command, "--standalone", "session", "list", "--format", "json"], {
    cwd: project,
    env,
    stdout: "pipe",
    stderr: "inherit",
  })
  const output = await new Response(cli.stdout).text()
  assert.equal(await cli.exited, 0)
  const sessions = JSON.parse(output)
  assert.equal(sessions.length, 1)
  assert.equal(sessions[0].title, title)
  console.log("PASS — IMOY SDK → SQLite → CLI local server")
} finally {
  await rm(root, { recursive: true, force: true, maxRetries: 3 })
}
