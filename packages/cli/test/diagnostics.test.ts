import { expect, test } from "bun:test"
import { readdir, readFile } from "node:fs/promises"
import { join } from "node:path"
import { cliDiagnostics } from "../src/util/diagnostics"
import { IMOY_VERSION } from "../src/version"
import { isolatedEnv } from "./fixture/environment"
import { tmpdir } from "./fixture/tmpdir"

test("redacts separate, inline and repeated sensitive options without altering argv", () => {
  for (const flag of [
    "--answer",
    "--header",
    "--data",
    "--env",
    "--param",
    "--prompt",
    "-H",
    "-d",
    "--H",
    "--d",
    "-p",
  ]) {
    const args = Object.freeze([flag, "key=private", flag + "=key=private"])
    const output = cliDiagnostics(args)
    expect(output.args).toEqual([flag, "<redacted>", flag + "=<redacted>"])
    expect(output.message("Invalid key=private")).toBe("Invalid <redacted>")
  }
  expect(cliDiagnostics(["api", "GET", "/api/info?token=private", "-Hprivate", "-dprivate"]).args).toEqual([
    "api",
    "GET",
    "/api/info?<redacted>",
    "-H<redacted>",
    "-d<redacted>",
  ])
  expect(cliDiagnostics(["mcp", "add", "demo", "--", "server", "--key", "private"]).args).not.toContain("private")
  expect(cliDiagnostics(["run", "private", "message"]).args).toEqual(["run", "<redacted>", "<redacted>"])
  const error = cliDiagnostics(["--env=KEY=private-env", "-H", "X-Test: private-header"])
  expect(error.message("private-env and private-header")).toBe("<redacted> and <redacted>")
  const overlapping = cliDiagnostics(["--data", "private", "--data=private-long", "--data", "private\nline"])
  expect(overlapping.message('private-long, "private\\nline"')).toBe('<redacted>, "<redacted>"')
  expect(cliDiagnostics(["service", "set", "env", "TOKEN=private"]).args.at(-1)).toBe("<redacted>")
})

test("keeps URL locations without userinfo, queries or fragments", () => {
  const diagnostic = cliDiagnostics(["--server", "user:private-pass@localhost:8080?token=private-query"])
  expect(diagnostic.message("private-pass and private-query")).toBe("<redacted> and <redacted>")
  expect(
    cliDiagnostics([
      "--server",
      "user:private@localhost:8080",
      "--url=https://user:private@example.org/path?query=private#private",
      "https://user:private@example.org/import#private",
    ]).args,
  ).toEqual([
    "--server",
    "localhost:8080",
    "--url=https://example.org/path?<redacted>",
    "https://example.org/import?<redacted>",
  ])
})

test("API errors and parser failures keep sensitive input out of the CLI log and stderr", async () => {
  await using root = await tmpdir()
  using server = Bun.serve({
    hostname: "127.0.0.1",
    port: 0,
    fetch: (request) => {
      if (new URL(request.url).pathname === "/api/status") {
        return new Response(null, { status: 400, statusText: "private-response" })
      }
      return Response.json({ version: IMOY_VERSION, pid: process.pid, urls: [] })
    },
  })
  const endpoint = server.url.origin
  for (const [args, expected] of [
    [
      [
        "api",
        "POST",
        "/api/info?key=private-query",
        "--server",
        endpoint,
        "-H",
        "private-header",
        "-d",
        "private-body",
      ],
      "Invalid header",
    ],
    [["api", "GET", "/api/info", "--server", endpoint, "--header=bad name:private-header"], "Invalid header"],
    [["api", "session.list", "--param", "private-invalid"], "key=value"],
    [["api", "GET", "/api/status", "--server", endpoint], "HTTP 400"],
    [["--server", "http://user:private-pass@127.0.0.1:9/?a=private-url", "session", "list"], "server"],
  ] as const) {
    const child = Bun.spawn([process.execPath, join(import.meta.dir, "../src/index.ts"), ...args], {
      env: isolatedEnv(root.path),
      stdout: "ignore",
      stderr: "pipe",
    })
    const stderr = await new Response(child.stderr).text()
    expect(await child.exited).not.toBe(0)
    expect(stderr.toLowerCase()).toContain(expected.toLowerCase())
    expect(stderr).not.toContain("private-")
  }
  const dir = join(root.path, ".imoy", "logs")
  const logs = (await Promise.all((await readdir(dir)).map((name) => readFile(join(dir, name), "utf8")))).join("")
  expect(logs).toContain("cli starting")
  expect(logs).toContain("cli process failed")
  expect(logs).toContain("<redacted>")
  expect(logs).not.toContain("private-")
}, 60000)
