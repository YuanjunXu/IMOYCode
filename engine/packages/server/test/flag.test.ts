import fs from "node:fs/promises"
import path from "node:path"
import { expect } from "bun:test"
import { Flag } from "@opencode/core/flag"
import { Effect } from "effect"
import { tmpdir } from "../../core/test/fixture/tmpdir"
import { it } from "../../core/test/lib/effect"
import { ServerFetch } from "../src/fetch"

/** Requests the flags of a fresh location, written with `project` as its opencode.json, on a server of `channel`. */
const request = (input: { channel: "dev" | "latest"; overrides?: string; project?: object }) =>
  Effect.gen(function* () {
    const tmp = yield* Effect.acquireDisposable(Effect.promise(() => tmpdir("opencode-flag-endpoint-")))
    const global = path.join(tmp.path, "global")
    const project = path.join(tmp.path, "project")
    yield* Effect.promise(() => fs.mkdir(global))
    yield* Effect.promise(() => fs.mkdir(project))
    if (input.project)
      yield* Effect.promise(() => Bun.write(path.join(project, "opencode.json"), JSON.stringify(input.project)))
    const handler = yield* ServerFetch.make({
      app: { channel: input.channel, version: "test" },
      database: { path: ":memory:" },
      config: { directory: global, claude: false },
      fs: { filewatcher: false },
      models: { fetch: false },
    }).pipe(Effect.provideService(Flag.Overrides, input.overrides))
    const url = new URL("/api/experimental/flag", "http://opencode.local")
    url.searchParams.set("location[directory]", project)
    const response = yield* Effect.promise(() => handler(new Request(url)))
    return { handler, status: response.status, body: yield* Effect.promise(() => response.json()), project }
  })

it.live("reports full_codemode on by default in dev builds", () =>
  Effect.gen(function* () {
    const result = yield* request({ channel: "dev" })
    expect(result.status).toBe(200)
    expect(result.body).toEqual({
      location: expect.objectContaining({ directory: result.project }),
      data: {
        full_codemode: true,
        home_memory: true,
        mcp_apps: true,
        sidebar_multi_select: true,
        side_threads: false,
        tool_updates: false,
      },
    })
  }),
)

it.live("reports full_codemode off by default in releases", () =>
  Effect.gen(function* () {
    const result = yield* request({ channel: "latest" })
    expect(result.body.data).toEqual({
      full_codemode: false,
      home_memory: false,
      mcp_apps: false,
      sidebar_multi_select: false,
      side_threads: false,
      tool_updates: false,
    })
  }),
)

it.live("follows the project's opencode.json", () =>
  Effect.gen(function* () {
    const on = yield* request({ channel: "latest", project: { experimental: { full_codemode: true } } })
    const off = yield* request({ channel: "dev", project: { experimental: { full_codemode: false } } })
    expect(on.body.data).toEqual({
      full_codemode: true,
      home_memory: false,
      mcp_apps: false,
      sidebar_multi_select: false,
      side_threads: false,
      tool_updates: false,
    })
    expect(off.body.data).toEqual({
      full_codemode: false,
      home_memory: true,
      mcp_apps: true,
      sidebar_multi_select: true,
      side_threads: false,
      tool_updates: false,
    })
  }),
)

it.live("lets OPENCODE_FLAGS override config", () =>
  Effect.gen(function* () {
    const on = yield* request({
      channel: "latest",
      overrides: "full_codemode,tool_updates",
      project: { experimental: { full_codemode: false, tool_updates: false } },
    })
    const off = yield* request({ channel: "dev", overrides: "-full_codemode,-home_memory,side_threads" })
    expect(on.body.data).toEqual({
      full_codemode: true,
      home_memory: false,
      mcp_apps: false,
      sidebar_multi_select: false,
      side_threads: false,
      tool_updates: true,
    })
    expect(off.body.data).toEqual({
      full_codemode: false,
      home_memory: false,
      mcp_apps: true,
      sidebar_multi_select: true,
      side_threads: true,
      tool_updates: false,
    })
  }),
)

it.live("only reports allowlisted flags", () =>
  Effect.gen(function* () {
    const result = yield* request({ channel: "dev", overrides: "all" })
    expect(Object.keys(result.body.data)).toEqual([
      "full_codemode",
      "home_memory",
      "mcp_apps",
      "sidebar_multi_select",
      "side_threads",
      "tool_updates",
    ])
    expect(result.body.data.side_threads).toBe(false)
    expect(result.body.data.tool_updates).toBe(false)
  }),
)

it.live("checks side_threads in the session project before forking", () =>
  Effect.gen(function* () {
    const { handler, project } = yield* request({ channel: "dev", overrides: "all" })
    const other = path.join(project, "..", "opt-in")
    yield* Effect.promise(() => fs.mkdir(other))
    const config = JSON.stringify({ experimental: { side_threads: true } })
    yield* Effect.promise(() => Bun.write(path.join(other, "opencode.json"), config))
    const post = (endpoint: string, body: object) =>
      Effect.promise(() =>
        handler(
          new Request(new URL(endpoint, "http://opencode.local"), {
            method: "POST",
            headers: { "content-type": "application/json" },
            body: JSON.stringify(body),
          }),
        ),
      )
    for (const directory of [project, other]) {
      const session = yield* post("/api/session", { location: { directory } })
      expect(session.status).toBe(200)
      const { data } = yield* Effect.promise(() => session.json())
      const response = yield* post(`/api/experimental/session/${data.id}/side`, { question: "What changed?" })
      expect(response.status).toBe(400)
      expect(yield* Effect.promise(() => response.json())).toMatchObject({
        kind: directory === project ? "side_threads_disabled" : "empty_session",
      })
    }
  }),
)
