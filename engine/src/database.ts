import path from "node:path"

export function databasePath(data: string, channel = "local") {
  const filename =
    process.env.IMOY_DB ??
    (["latest", "dev", "beta", "next", "prod"].includes(channel) ||
    process.env.IMOY_DISABLE_CHANNEL_DB === "1" ||
    process.env.IMOY_DISABLE_CHANNEL_DB === "true"
      ? "imoy.db"
      : `imoy-${channel.replace(/[^a-zA-Z0-9._-]/g, "-")}.db`)
  return filename === ":memory:" ? filename : path.resolve(data, filename)
}
