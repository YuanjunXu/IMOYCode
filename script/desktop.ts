import { existsSync } from "node:fs"
import { resolve } from "node:path"
import product from "../package.json"
import upstream from "../engine/upstream.json"

const root = resolve(import.meta.dir, "..")
const engine = resolve(root, "dist/IMOY/OpenCode Browser Engine")
const useBundle =
  process.platform === "win32" &&
  !process.env.IMOY_BROWSER_ENGINE_SOURCE &&
  !process.env.IMOY_BROWSER_ENGINE_APP &&
  !process.env.IMOY_BROWSER_ENGINE_BIN &&
  existsSync(resolve(engine, "opencode-browser-engine.exe"))
const app = Bun.spawn(["cargo", "run", "--locked", "-p", "opencode-desktop", "--", ...process.argv.slice(2)], {
  cwd: resolve(root, "packages/desktop"),
  env: {
    ...process.env,
    ...(useBundle ? { IMOY_BROWSER_ENGINE_APP: engine } : {}),
    IMOY_RUNE_WINDOW_TITLE: process.env.IMOY_RUNE_WINDOW_TITLE ?? "IMOY",
    IMOY_RUNE_SERVICE_FILE: "service-local.json",
    IMOY_RUNE_ENGINE_VERSION: upstream.tag,
    IMOY_DESKTOP_CLI_DEV: resolve(root, "packages/cli"),
    IMOY_DESKTOP_SERVER_CHANNEL: "local",
    IMOY_VERSION: product.version,
  },
  stdin: "inherit",
  stdout: "inherit",
  stderr: "inherit",
})
process.exitCode = await app.exited
