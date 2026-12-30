import { isDeepStrictEqual } from "node:util"
import type { McpServer } from "@agentclientprotocol/sdk"
import { KeyedMutex } from "@imoycode/engine/keyed-mutex"
import type { OpenCodeClient } from "@opencode/client/effect"
import { Mcp } from "@opencode/schema/mcp"
import { FSUtil } from "@opencode/util/fs-util"
import { Effect } from "effect"
import { ACPClient } from "./client"

export type SupportedMcpServer = Exclude<McpServer, { readonly type: "acp" | "sse" }>
const parallel = { concurrency: "unbounded", discard: true } as const

export type Owner = {
  readonly cwd: string
  readonly directory: string
  readonly servers: Map<string, Mcp.ServerConfig>
}

export function owner(
  cwd: string,
  previous: Owner | undefined,
  servers: readonly SupportedMcpServer[],
): Owner | undefined {
  if (!previous && !servers.length) return
  const directory = FSUtil.resolve(cwd)
  if (previous?.directory === directory) return previous
  if (servers.length) return { cwd, directory, servers: new Map() }
}

export function make(client: OpenCodeClient) {
  const locks = KeyedMutex.makeUnsafe<string>()
  // 同目录同名服务由最后一次成功注册的会话决定配置。
  const locations = new Map<string, Map<string, Owner[]>>()
  let closed = false

  function shutdown(directory?: string) {
    if (directory === undefined) locations.clear()
    else locations.delete(FSUtil.resolve(directory))
  }

  const remove = (server: string, directory: string) =>
    client.experimental.mcp.remove({ server, location: { directory } }).pipe(Effect.ignore)

  function register(owner: Owner, servers: readonly SupportedMcpServer[], current: () => boolean) {
    return Effect.gen(function* () {
      if (closed || !current()) return
      const active = locations.get(owner.directory) ?? new Map<string, Owner[]>()
      locations.set(owner.directory, active)
      const requested = servers.length ? new Map(owner.servers) : owner.servers
      for (const server of servers) requested.set(server.name, mcpConfig(server))
      const location = { directory: owner.cwd }
      yield* Effect.forEach(
        requested,
        ([server, config]) =>
          Effect.gen(function* () {
            const owners = active.get(server) ?? []
            const index = owners.indexOf(owner)
            if (index >= 0 && isDeepStrictEqual(owner.servers.get(server), config)) return
            yield* client.experimental.mcp.add({ server, location, config }).pipe(Effect.catch(ACPClient.classify))
            owner.servers.set(server, config)
            if (index >= 0) owners.splice(index, 1)
            owners.push(owner)
            active.set(server, owners)
          }).pipe(Effect.uninterruptible),
        parallel,
      )
    }).pipe(locks.withLock(owner.directory))
  }

  function needsRestore(owner: Owner) {
    const active = locations.get(owner.directory)
    for (const server of owner.servers.keys()) {
      if (!active?.get(server)?.includes(owner)) return true
    }
    return false
  }

  function release(owner: Owner) {
    return Effect.gen(function* () {
      const active = locations.get(owner.directory)
      if (!active) return
      const location = { directory: owner.cwd }
      yield* Effect.forEach(
        owner.servers,
        ([server, config]) =>
          Effect.gen(function* () {
            const owners = active.get(server)
            if (!owners) return
            const index = owners.indexOf(owner)
            if (index < 0) return
            owners.splice(index, 1)
            if (index < owners.length) return
            const previous = owners.at(-1)?.servers.get(server)
            if (previous) {
              if (isDeepStrictEqual(previous, config)) return
              const restored = yield* client.experimental.mcp
                .add({ server, location, config: previous })
                .pipe(Effect.isSuccess)
              if (restored) return
            }
            // 回退失败时清除旧配置，保留的会话会在下次提问时重试。
            active.delete(server)
            yield* remove(server, owner.cwd)
          }),
        parallel,
      )
      if (!active.size && locations.get(owner.directory) === active) locations.delete(owner.directory)
    }).pipe(locks.withLock(owner.directory), Effect.uninterruptible)
  }

  // 客户端断开时每个目录的同名服务只清理一次。
  const close = Effect.gen(function* () {
    closed = true
    yield* Effect.forEach(
      [...locations.keys()],
      (directory) =>
        Effect.gen(function* () {
          const active = locations.get(directory)
          if (!active) return
          locations.delete(directory)
          yield* Effect.forEach(active, ([server, owners]) => remove(server, owners.at(-1)?.cwd ?? directory), parallel)
        }).pipe(locks.withLock(directory)),
      parallel,
    )
  })

  return { register, release, shutdown, needsRestore, close }
}

function mcpConfig(server: SupportedMcpServer) {
  if ("type" in server) {
    return new Mcp.RemoteConfig({
      type: "remote",
      url: server.url,
      headers: Object.fromEntries(server.headers.map((header) => [header.name, header.value])),
      oauth: false,
    })
  }
  return new Mcp.LocalConfig({
    type: "local",
    command: [server.command, ...server.args],
    environment: Object.fromEntries(server.env.map((entry) => [entry.name, entry.value])),
  })
}

export * as ACPMcp from "./mcp"
