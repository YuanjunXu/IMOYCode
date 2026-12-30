export * as ServiceRegistration from "./service-registration"

import { Service } from "@opencode/client/effect/service"
import { readFileSync } from "node:fs"
import path from "node:path"
import { Duration, Effect, FileSystem, Schedule, Schema } from "effect"
import { HttpServer } from "effect/http"
import { NetAddress } from "effect/net"
import { IMOY_ENGINE, IMOY_VERSION } from "../version"
import { diagnosticUrl } from "../util/diagnostics"

const Info = Schema.Struct({ ...Service.Info.fields, engine: Schema.optional(Schema.String) })
type Info = typeof Info.Type
const infoJson = Schema.fromJsonString(Info)
const encodeInfo = Schema.encodeEffect(infoJson)
export const decodeInfo = Schema.decodeUnknownEffect(infoJson)
const parseInfo = Schema.decodeUnknownSync(infoJson)

// ensure 替换服务后会再次探测，同一回调必须读取新实例的引擎标签。
export function versionCheck(file: string) {
  return (version: string) => {
    if (version !== IMOY_VERSION) return false
    try {
      const info = parseInfo(readFileSync(file, "utf8"))
      return info.version === version && info.engine === IMOY_ENGINE
    } catch {
      return false
    }
  }
}

export const register = Effect.fnUntraced(function* (options: {
  readonly address: NetAddress.SocketAddress
  readonly password: string
  readonly id: string
  readonly file: string
  readonly shutdown: Effect.Effect<void>
  readonly checkInterval?: Duration.Input
}) {
  const fs = yield* FileSystem.FileSystem
  const temp = options.file + "." + options.id + ".tmp"
  yield* fs.makeDirectory(path.dirname(options.file), { recursive: true })
  const info = {
    id: options.id,
    version: IMOY_VERSION,
    engine: IMOY_ENGINE,
    url: HttpServer.formatAddress(options.address),
    pid: process.pid,
    password: options.password,
  }
  const encoded = yield* encodeInfo(info)
  const current = fs.readFileString(options.file).pipe(Effect.flatMap(decodeInfo))
  const owns = (found: Info) =>
    found.id === info.id &&
    found.version === info.version &&
    found.engine === info.engine &&
    found.url === info.url &&
    found.pid === info.pid &&
    found.password === info.password
  yield* fs.writeFileString(temp, encoded, { mode: 0o600 }).pipe(
    // Windows rename can fail with EPERM while a contender or test polls the registration file.
    Effect.andThen(
      fs.rename(temp, options.file).pipe(Effect.retry({ times: 20, schedule: Schedule.spaced("10 millis") })),
    ),
  )
  yield* current.pipe(
    Effect.catchCause((cause) =>
      Effect.logWarning("managed service registration check failed; shutting down", {
        serviceID: options.id,
        servicePID: process.pid,
        registration: options.file,
      }).pipe(Effect.andThen(Effect.failCause(cause))),
    ),
    Effect.tap((found) =>
      owns(found)
        ? Effect.void
        : Effect.logWarning("managed service registration replaced; shutting down", {
            serviceID: options.id,
            servicePID: process.pid,
            registration: options.file,
            observedServiceID: found.id,
            observedServicePID: found.pid,
            observedVersion: found.version,
            observedURL: diagnosticUrl(found.url),
          }),
    ),
    Effect.filterOrFail(owns),
    Effect.repeat(Schedule.spaced(options.checkInterval ?? "5 seconds")),
    Effect.ignore,
    Effect.andThen(options.shutdown),
    Effect.forkScoped,
  )
  return current.pipe(
    Effect.flatMap((found) => (owns(found) ? fs.remove(options.file) : Effect.void)),
    Effect.ignore,
  )
})
