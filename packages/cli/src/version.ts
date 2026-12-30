import pkg from "../package.json"
import upstream from "../../../engine/upstream.json"
import { Option, Schema } from "effect"

declare const IMOY_VERSION: string
declare const IMOY_CHANNEL: string
declare const IMOY_ARTIFACT: string
declare const IMOY_RELEASE_HIGHLIGHTS: string

const version = typeof IMOY_VERSION === "string" ? IMOY_VERSION : pkg.version
const channel = typeof IMOY_CHANNEL === "string" ? IMOY_CHANNEL : "local"
const artifact = typeof IMOY_ARTIFACT === "string" ? IMOY_ARTIFACT : "cli"
// Stable release builds embed the release notes' Highlights; every other build has none.
const highlights =
  typeof IMOY_RELEASE_HIGHLIGHTS === "string"
    ? Option.getOrElse(
        Schema.decodeUnknownOption(
          Schema.fromJsonString(Schema.Array(Schema.Struct({ title: Schema.String, body: Schema.String }))),
        )(IMOY_RELEASE_HIGHLIGHTS),
        () => [],
      )
    : []

export {
  version as IMOY_VERSION,
  channel as IMOY_CHANNEL,
  artifact as IMOY_ARTIFACT,
  highlights as IMOY_HIGHLIGHTS,
}
export const IMOY_LOCAL = channel === "local"
export const IMOY_ENGINE = upstream.tag
