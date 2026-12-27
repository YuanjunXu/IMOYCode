#!/usr/bin/env bun
import { execFileSync } from "node:child_process"
import { realpathSync } from "node:fs"
import path from "node:path"
import { argumentsFor, install, jsonText, lockVersions, manifest } from "./dependencies"
import { engine, root, runBun, temporary } from "./workspace"

type Edit = {
  readonly name: string
  // Bundled chunk the code lives in: `public-<hash>` (client), `src-<hash>` (bundled core) or `index-<hash>` (types).
  readonly chunk: "public" | "src" | "index"
  readonly find: (format: Format) => string
  readonly replace: (format: Format) => string
}

type Format = {
  readonly extension: "mjs" | "cjs"
  readonly types: "d.mts" | "d.cts"
  // How the chunk refers to core helpers and zod in each build.
  readonly core: string
  readonly zod: string
}

const formats: ReadonlyArray<Format> = [
  { extension: "mjs", types: "d.mts", core: "", zod: "z" },
  { extension: "cjs", types: "d.cts", core: "require_src.", zod: "zod_v4" },
]

const edits: ReadonlyArray<Edit> = [
  {
    // #48937: keep the server URL's query off OAuth metadata discovery URLs.
    name: "metadata discovery query",
    chunk: "public",
    find: () => "\t\turl.search = issuer.search;\n",
    replace: () => "",
  },
  {
    // #50519: don't force a consent prompt on every login that asks for offline_access.
    name: "offline_access consent prompt",
    chunk: "public",
    find: () =>
      '\tif (scope?.split(" ").includes("offline_access")) authorizationUrl.searchParams.append("prompt", "consent");\n',
    replace: () => "",
  },
  {
    // #61185: hand an input-required request's options to the handler (`mcpReq.origin`), so an elicitation reaches
    // the caller that brought its own handler.
    name: "input-required origin",
    chunk: "public",
    find: () => "\t\t\tbuildContext: (baseCtx) => this.buildContext(baseCtx, void 0),\n",
    replace: () =>
      [
        "\t\t\tbuildContext: (baseCtx) => this.buildContext({",
        "\t\t\t\t...baseCtx,",
        "\t\t\t\tmcpReq: {",
        "\t\t\t\t\t...baseCtx.mcpReq,",
        "\t\t\t\t\torigin: {",
        "\t\t\t\t\t\trequest: flow.request,",
        "\t\t\t\t\t\toptions: flow.options",
        "\t\t\t\t\t}",
        "\t\t\t\t}",
        "\t\t\t}, void 0),",
        "",
      ].join("\n"),
  },
  {
    // #60733: listed tools are unchecked (see below), so tolerate entries that are not objects.
    name: "x-mcp-header scan of unchecked tools",
    chunk: "public",
    find: (format) =>
      `\t\tconst filtered = result.tools.filter((tool) => {\n\t\t\tconst scan = ${format.core}scanXMcpHeaderDeclarations(tool.inputSchema);`,
    replace: (format) =>
      `\t\tconst filtered = result.tools.filter((tool) => {\n\t\t\tconst scan = ${format.core}scanXMcpHeaderDeclarations(tool?.inputSchema);`,
  },
  {
    // #58224: accept output schemas whose root is not an object.
    name: "tool outputSchema",
    chunk: "src",
    find: ({ zod }) =>
      [
        `\t\toutputSchema: ${zod}.object({`,
        `\t\t\ttype: ${zod}.literal("object"),`,
        `\t\t\tproperties: ${zod}.record(${zod}.string(), JSONValueSchema$1).optional(),`,
        `\t\t\trequired: ${zod}.array(${zod}.string()).optional()`,
        `\t\t}).catchall(${zod}.unknown()).optional(),`,
        "",
      ].join("\n"),
    replace: ({ zod }) => `\t\toutputSchema: ${zod}.looseObject({ $schema: ${zod}.string().optional() }).optional(),\n`,
  },
  {
    // #60733: leave listed tools unchecked so one malformed tool doesn't fail the list; McpClient checks each one.
    name: "legacy tools/list result",
    chunk: "src",
    find: ({ zod }) =>
      `const ListToolsResultSchema$1 = PaginatedResultSchema$1.extend({ tools: ${zod}.array(ToolSchema$1) });`,
    replace: ({ zod }) =>
      `const ListToolsResultSchema$1 = PaginatedResultSchema$1.extend({ tools: ${zod}.array(${zod}.unknown()) });`,
  },
  {
    // #60733: the same for the 2026-07-28 wire result.
    name: "modern tools/list result",
    chunk: "src",
    find: ({ zod }) => `\t\ttools: ${zod}.array(ToolSchema$1),\n\t\tnextCursor`,
    replace: ({ zod }) => `\t\ttools: ${zod}.array(${zod}.unknown()),\n\t\tnextCursor`,
  },
  {
    // #60733: the same for the lifted 2026-07-28 result.
    name: "lifted tools/list result",
    chunk: "src",
    find: ({ zod }) => `\t\t\ttools: ${zod}.array(ToolSchema$1),\n\t\t\tnextCursor`,
    replace: ({ zod }) => `\t\t\ttools: ${zod}.array(${zod}.unknown()),\n\t\t\tnextCursor`,
  },
  {
    // #63254: send `Mcp-Name` from `params.name` on the MCP Events (SEP-3415) requests that name an event.
    name: "events Mcp-Name",
    chunk: "src",
    find: () => '\t"tasks/cancel": "taskId"\n};\n',
    replace: () =>
      [
        '\t"tasks/cancel": "taskId",',
        '\t"events/poll": "name",',
        '\t"events/stream": "name",',
        '\t"events/subscribe": "name",',
        '\t"events/unsubscribe": "name"',
        "};",
        "",
      ].join("\n"),
  },
  {
    // #63254: report a request's JSON-RPC id before it is sent, so `events/stream` notifications can be routed.
    name: "request id",
    chunk: "src",
    find: () => "\t\t\tconst messageId = this._requestMessageId++;\n\t\t\tcleanupMessageId = messageId;\n",
    replace: () =>
      "\t\t\tconst messageId = this._requestMessageId++;\n\t\t\toptions?.onRequestId?.(messageId);\n\t\t\tcleanupMessageId = messageId;\n",
  },
  {
    // #63254: `timeout: Infinity` sets no timer (setTimeout fires at once past 2^31 - 1 ms), for streams kept by heartbeats.
    name: "no request timeout",
    chunk: "src",
    find: () => "resetTimeoutOnProgress = false) {\n\t\tthis._timeoutInfo.set(messageId, {\n",
    replace: () =>
      "resetTimeoutOnProgress = false) {\n\t\tif (timeout === Infinity) return;\n\t\tthis._timeoutInfo.set(messageId, {\n",
  },
  {
    // #63254: the types of the two options above.
    name: "request id and timeout types",
    chunk: "index",
    find: () => "  allowInputRequired?: boolean;\n} & TransportSendOptions;\n",
    replace: () =>
      [
        "  allowInputRequired?: boolean;",
        "  /**",
        "   * Called with the request's JSON-RPC id right before it is sent.",
        "   * A `timeout` of `Infinity` disables the request timeout.",
        "   */",
        "  onRequestId?: (id: number) => void;",
        "} & TransportSendOptions;",
        "",
      ].join("\n"),
  },
  {
    // #68068: the error code used when a response stream ends before its response arrives.
    name: "response stream ended error",
    chunk: "src",
    find: () => '\tSdkErrorCode$1["ConnectionClosed"] = "CONNECTION_CLOSED";\n\t/** Failed to send message */\n',
    replace: () =>
      [
        '\tSdkErrorCode$1["ConnectionClosed"] = "CONNECTION_CLOSED";',
        "\t/** The request's response stream ended, and could not be resumed, before its response arrived */",
        '\tSdkErrorCode$1["ResponseStreamEnded"] = "RESPONSE_STREAM_ENDED";',
        "\t/** Failed to send message */",
        "",
      ].join("\n"),
  },
  {
    // #68068: fail a pending request when its response stream ends before the response arrives.
    name: "response stream end callback",
    chunk: "src",
    find: () => "\t\t\t\theaders,\n\t\t\t\trequestSignal: requestAbort?.signal\n\t\t\t}).catch((error) => {\n",
    replace: () =>
      [
        "\t\t\t\theaders,",
        "\t\t\t\trequestSignal: requestAbort?.signal,",
        "\t\t\t\tonRequestStreamEnd: () => {",
        '\t\t\t\t\tif (this._responseHandlers.has(messageId)) cancel(new SdkError(SdkErrorCode.ResponseStreamEnded, "Response stream ended before the response arrived"));',
        "\t\t\t\t}",
        "\t\t\t}).catch((error) => {",
        "",
      ].join("\n"),
  },
  {
    // #68068: expose the response stream error in the SDK types.
    name: "response stream ended error type",
    chunk: "index",
    find: () => '  ConnectionClosed = "CONNECTION_CLOSED",\n  /** Failed to send message */\n',
    replace: () =>
      [
        '  ConnectionClosed = "CONNECTION_CLOSED",',
        "  /** The request's response stream ended, and could not be resumed, before its response arrived */",
        '  ResponseStreamEnded = "RESPONSE_STREAM_ENDED",',
        "  /** Failed to send message */",
        "",
      ].join("\n"),
  },
]

const args = argumentsFor("mcp")
const pkg = "@modelcontextprotocol/client"
const packages = [pkg, "@modelcontextprotocol/core", "@modelcontextprotocol/server"]
const pinned = (await Bun.file(path.join(engine, "core/package.json")).json()).dependencies as Record<string, string>
const version = args.check ? (manifest.overrides[pkg] ?? pinned[pkg]) : args.version
const target = pkg + "@" + version
const patchFile = "patches/" + target.replace("/", "%2F") + ".patch"

async function verifyInstalled(dir: string) {
  const missing: string[] = []
  for (const [format, files] of await chunks(dir)) {
    for (const edit of edits) {
      const text = await Bun.file(files[edit.chunk]).text()
      const replacement = edit.replace(format)
      if (text.includes(edit.find(format)) || (replacement !== "" && !text.includes(replacement))) {
        missing.push(`${edit.name} (${format.extension})`)
      }
    }
  }
  if (missing.length) throw new Error("MCP 补丁缺少 " + missing.join(", "))
}

async function verify() {
  lockVersions(packages, version)
  const patch = Bun.file(path.join(root, patchFile))
  if (manifest.patchedDependencies[target] !== patchFile || !(await patch.exists()) || !patch.size) {
    throw new Error("MCP 补丁配置与安装版本不匹配 " + patchFile)
  }
  for (const id of packages) {
    const file = Bun.resolveSync(id + "/package.json", path.join(engine, "core"))
    if ((await Bun.file(file).json()).version !== version) throw new Error("安装版本不匹配 " + id)
    if (id === pkg) await verifyInstalled(path.dirname(file))
  }
  console.log(`MCP SDK ${version}，ESM 和 CommonJS 各 ${edits.length} 项补丁通过检查`)
}

async function buildPatch(dir: string) {
  // 在独立工作区重建补丁，不触碰当前安装目录。
  const project = { name: "imoy-mcp-patch", private: true, workspaces: [], dependencies: { [pkg]: version } }
  await Bun.write(path.join(dir, "package.json"), jsonText(project))
  runBun(dir, "install", "--ignore-scripts", "--linker", "hoisted")
  const cmd = execFileSync(process.execPath, ["patch", target], {
    cwd: dir,
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"],
  })
  const prepared = cmd.match(/bun patch --commit ['"]([^'"]+)['"]/)?.[1] ?? "node_modules/" + pkg
  const src = realpathSync(path.resolve(dir, prepared))
  if (!src.startsWith(dir + path.sep)) throw new Error("临时补丁目录超出范围 " + src)
  for (const [file, text] of await apply(src)) await Bun.write(file, text)
  runBun(dir, "patch", "--commit", prepared)
  const result = await Bun.file(path.join(dir, patchFile)).text()
  if (!result.includes("diff --git a/dist/")) throw new Error("无法生成 MCP SDK 补丁")
  await verifyInstalled(src)
  return result
}

if (args.check) {
  await verify()
} else {
  const patch = await temporary(buildPatch)
  const previous = Object.keys(manifest.patchedDependencies).find((name) => name.startsWith(pkg + "@"))
  const changes = new Map<string, string | undefined>()
  if (previous === target && (await Bun.file(path.join(root, patchFile)).exists())) {
    const current = await Bun.file(path.join(root, patchFile)).text()
    if (patch !== current) throw new Error("同版本补丁与仓库原件不同，已停止覆盖 " + patchFile)
    console.log("重建补丁与仓库原件逐字节一致")
  }
  if (previous && previous !== target) {
    const old = manifest.patchedDependencies[previous]
    if (old !== "patches/" + previous.replace("/", "%2F") + ".patch") throw new Error("MCP 补丁路径异常 " + old)
    changes.set(old, undefined)
    delete manifest.patchedDependencies[previous]
  }
  manifest.patchedDependencies[target] = patchFile
  // 引擎包保持上游版本，产品需要单独升级时由根工作区覆盖。
  for (const name of packages) {
    if (pinned[name] === version) delete manifest.overrides[name]
    else manifest.overrides[name] = version
  }
  changes.set("package.json", jsonText(manifest))
  changes.set(patchFile, patch)
  console.log(`已验证 ${target} 的 ${edits.length} 组补丁，目标为 ${patchFile}`)
  if (!args.dryRun) await install(changes, verify)
}

// Applies every edit to the chunks under `dir` and returns the edited files. Throws naming the first edit whose
// code is not found exactly once.
async function apply(dir: string) {
  const edited = new Map<string, string>()
  for (const [format, files] of await chunks(dir)) {
    for (const file of Object.values(files)) edited.set(file, await Bun.file(file).text())
    for (const edit of edits) {
      const text = edited.get(files[edit.chunk])!
      const find = edit.find(format)
      const count = text.split(find).length - 1
      if (count !== 1) throw new Error(`edit "${edit.name}" matched ${count} times in ${files[edit.chunk]}, expected 1`)
      edited.set(
        files[edit.chunk],
        text.replace(find, () => edit.replace(format)),
      )
    }
  }
  return edited
}

// The one `public-*` and `src-*` chunk and `index-*` type chunk per build under `dir`.
async function chunks(dir: string) {
  return Promise.all(
    formats.map(async (format) => {
      const find = async (chunk: Edit["chunk"]) => {
        const pattern = `dist/${chunk}-*.${chunk === "index" ? format.types : format.extension}`
        const candidates = await Array.fromAsync(new Bun.Glob(pattern).scan({ cwd: dir }))
        const matches = candidates.filter((match) => Bun.file(path.join(dir, match)).size > 64)
        const [match] = matches
        if (match === undefined || matches.length !== 1)
          throw new Error(`expected one ${pattern} in ${dir}, found ${matches.length}`)
        return path.join(dir, match)
      }
      return [format, { public: await find("public"), src: await find("src"), index: await find("index") }] as const
    }),
  )
}
