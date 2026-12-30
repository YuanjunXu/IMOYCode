import { Service, type Endpoint, type EnsureOptions } from "@opencode/client/effect/service"
import { ClientError, isUnauthorizedError, OpenCode } from "@opencode/client/promise"
import { IMOY_VERSION } from "../version"
import { Effect, Option, Redacted } from "effect"
import { Server, Standalone } from "../commands/commands"
import { Env } from "../env"
import { ServiceConfig } from "./service-config"
import { start } from "./standalone"
import { errorMessage } from "../util/error"
import { diagnosticUrl } from "../util/diagnostics"

export type Args = {
  readonly server?: string
  readonly standalone?: boolean
  readonly mismatch?: "replace" | "ignore" | "error"
  /** Start the background service when none is running. When false, use a standalone server instead. */
  readonly autostart?: boolean
  readonly onStart?: EnsureOptions["onStart"]
}

export type Resolved = {
  readonly endpoint: Endpoint
  readonly service?: ReturnType<typeof managedService>
  /** A private server started for this command alone. */
  readonly standalone?: boolean
}

export const resolve = Effect.fn("cli.server-connection.resolve")(function* (args: Args = {}) {
  const serverFlag = yield* Effect.serviceOption(Server).pipe(Effect.map(Option.flatten))
  const standaloneFlag = yield* Effect.serviceOption(Standalone)
  const server = args.server ?? Option.getOrUndefined(serverFlag)
  const standalone = args.standalone ?? Option.getOrElse(standaloneFlag, () => false)
  if (server !== undefined && standalone)
    return yield* Effect.fail(new Error("--server and --standalone cannot be combined"))
  if (server !== undefined) {
    const password = yield* Env.password
    const endpoint = {
      url: server,
      auth: password ? { type: "basic" as const, username: "opencode", password: Redacted.value(password) } : undefined,
    } satisfies Endpoint
    const client = OpenCode.make({ baseUrl: endpoint.url, headers: Service.headers(endpoint) })
    const health = yield* Effect.tryPromise({
      try: () => client.server.info({ signal: AbortSignal.timeout(5_000) }),
      catch: (cause) => connectError(endpoint, cause),
    })
    if (health.version !== IMOY_VERSION)
      process.stderr.write(
        `Warning: Server at ${diagnosticUrl(endpoint.url)} has version ${health.version}; this client is ${IMOY_VERSION}. Continuing anyway.\n`,
      )
    return { endpoint } satisfies Resolved
  }
  if (standalone || (yield* ServiceConfig.read()).disabled === true) {
    return { endpoint: yield* start(), standalone: true } satisfies Resolved
  }

  const mismatch = args.mismatch ?? "ignore"
  const options = yield* ServiceConfig.options({ checkVersion: mismatch !== "ignore" })
  if (args.autostart === false) {
    const endpoint = yield* Service.discover(options)
    if (!endpoint) return { endpoint: yield* start(), standalone: true } satisfies Resolved
    return { endpoint, service: managedService(options) } satisfies Resolved
  }
  return {
    endpoint: yield* resolveManaged({ ...options, onStart: args.onStart }, mismatch),
    service: managedService(options),
  } satisfies Resolved
})

function managedService(options: EnsureOptions) {
  const reconnectOptions = { ...options, version: undefined, engine: undefined }
  return {
    reconnect: () => Service.ensure(reconnectOptions),
    restart: () =>
      Effect.gen(function* () {
        yield* Service.stop({ file: options.file, pty: "handoff" })
        yield* Service.ensure(reconnectOptions)
      }),
  }
}

export const shutdownPersistentPty = Effect.fn("cli.server-connection.shutdown-persistent-pty")(function* (
  options: EnsureOptions,
) {
  const endpoint = yield* Service.discover({ file: options.file })
  if (!endpoint) return
  const client = OpenCode.make({ baseUrl: endpoint.url, headers: Service.headers(endpoint) })
  yield* Effect.tryPromise(() => client.experimental.persistentPty.shutdown())
})

const resolveManaged = Effect.fnUntraced(function* (options: EnsureOptions, mismatch: NonNullable<Args["mismatch"]>) {
  if (mismatch === "replace") return yield* Service.ensure(options)
  if (mismatch === "ignore") return yield* Service.ensure({ ...options, version: undefined, engine: undefined })

  const compatible = yield* Service.discover(options)
  if (compatible !== undefined) return compatible
  const existing = yield* Service.discover({ file: options.file })
  if (existing !== undefined)
    return yield* Effect.fail(new Error("Background server version does not match this client"))
  return yield* Service.ensure(options)
})

function connectError(endpoint: Endpoint, cause: unknown) {
  const url = diagnosticUrl(endpoint.url)
  const detail = url === endpoint.url ? { cause } : undefined
  if (isUnauthorizedError(cause)) {
    return new Error(
      endpoint.auth === undefined
        ? `Server at ${url} requires a password; set IMOY_PASSWORD`
        : `Server at ${url} rejected the password`,
      detail,
    )
  }
  if (cause instanceof ClientError && cause.reason === "Transport")
    return new Error(
      `Could not reach server at ${url}` + (detail ? ": " + errorMessage(cause.cause ?? cause) : ""),
      detail,
    )
  const message = `Server at ${url} did not provide a compatible V2 health response`
  return new Error(message + (detail ? ": " + errorMessage(cause) : ""), detail)
}

export * as ServerConnection from "./server-connection"
