#!/usr/bin/env bun

import { existsSync } from "node:fs"
import { basename, dirname, join } from "node:path"
import { rememberClient } from "../../product/clients"

declare const IMOY_BUNDLED: boolean

if (typeof IMOY_BUNDLED === "undefined") await import("../../product/preload")
if (process.platform === "win32" && !["--version", "-v", "--help", "-h"].includes(process.argv[2])) {
  const entry = typeof IMOY_BUNDLED === "undefined" ? import.meta.path : process.execPath
  const bundled = basename(entry).toLowerCase() === "imoy-cli.exe" && existsSync(join(dirname(entry), "IMOY.exe"))
  if (!bundled && process.env.IMOY_CLIENT !== "desktop") rememberClient("cli", entry)
  const web = process.env.IMOY_WEB_DIR?.trim()
  if (web) rememberClient("web", join(web, "index.html"))
}
await import("./main")
