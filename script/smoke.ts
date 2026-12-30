import assert from "node:assert/strict"
import { mkdtemp, mkdir, rm } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join, resolve } from "node:path"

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

  const sdk = await openEngine({
    config: { project: false, claude: false },
    models: { fetch: false },
    fs: { filewatcher: false },
    fetch: async () => new Response(null, { status: 403 }),
  })
  const title = "IMOY " + crypto.randomUUID()
  try {
    const session = await sdk.sessions.create({ location: { directory: project }, title })
    assert.equal((await sdk.sessions.get({ sessionID: session.id })).title, title)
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
