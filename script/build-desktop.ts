import { copyFile, cp, mkdir, rm, writeFile } from "node:fs/promises"
import { createHash } from "node:crypto"
import { createReadStream } from "node:fs"
import { dirname, join, resolve } from "node:path"
import product from "../package.json"
import upstream from "../engine/upstream.json"

const root = resolve(import.meta.dir, "..")
const desktop = join(root, "packages/desktop")
const platform = process.platform === "win32" ? "windows" : process.platform
const suffix = process.platform === "win32" ? ".exe" : ""
const cli = join(root, "packages/cli/dist", `cli-${platform}-${process.arch}`, "bin/imoy" + suffix)
const installer = process.argv.includes("--installer")
const release = process.argv.includes("--release")
if (release && (!installer || !/^(?!0{64}$)[0-9a-f]{64}$/.test(process.env.IMOY_UPDATE_PUBLIC_KEY ?? ""))) {
  throw new Error("正式安装包需要 IMOY_UPDATE_PUBLIC_KEY（Ed25519 公钥的 64 位小写十六进制编码）")
}
if (installer && (process.platform !== "win32" || process.arch !== "x64")) {
  throw new Error("请在 Windows x64 上制作安装包")
}

async function run(cmd: string[], env = process.env) {
  const build = Bun.spawn(cmd, { cwd: desktop, env, stdout: "inherit", stderr: "inherit" })
  if ((await build.exited) !== 0) process.exit(1)
}

const target = resolve(desktop, process.env.CARGO_TARGET_DIR ?? "target", "debug")
const out = join(root, "dist", "IMOY")
const engineName = "OpenCode Browser Engine"
let engineBundle: string | undefined
if (process.platform === "win32" && process.env.IMOY_BUNDLE_BROWSER_ENGINE !== "0") {
  const arch = process.arch
  const engineScript = join(desktop, "apps/browser-engine/scripts/package-windows.ps1")
  const engineRoot = join(desktop, "apps/browser-engine/target/package")
  // Keep CEF's longest MSVC object paths below MAX_PATH.
  const engineTarget = join(root, ".cache/cef")
  const options = ["-Arch", arch, "-TargetDir", engineTarget, "-Out", engineRoot, "-StageOnly"]
  console.log(`Building bundled browser engine (${arch})`)
  await run(["pwsh", "-NoProfile", "-File", engineScript, ...options])
  engineBundle = join(engineRoot, `stage-${arch}`, engineName)
}

const env = {
  ...process.env,
  IMOY_RUNE_WINDOW_TITLE: process.env.IMOY_RUNE_WINDOW_TITLE ?? "IMOY",
  IMOY_RUNE_SERVICE_FILE: "service-local.json",
  IMOY_RUNE_ENGINE_VERSION: upstream.tag,
  IMOY_RUNE_VERSION: product.version,
}
if (installer) {
  const script = join(desktop, "apps/installer/scripts/package.ps1")
  const destination = release ? join(root, "dist/release") : join(root, "dist")
  const options = [
    "-Arch",
    "x64",
    "-Profile",
    "release-thin",
    "-NoPgo",
    release ? "-SkipZip" : "-SetupOnly",
    "-Out",
    destination,
  ]
  if (engineBundle) options.push("-BrowserEngineStage", dirname(engineBundle))
  await run(["pwsh", "-NoProfile", "-File", script, ...options], {
    ...env,
    IMOY_RUNE_BUILD_CHANNEL: release ? "stable" : "local",
    IMOY_RUNE_PACKAGED: "1",
    IMOY_RUNE_BUNDLE_CLI: "1",
    IMOY_RUNE_CLI_BIN: cli,
  })
  process.exit(0)
}

await run(["cargo", "build", "--locked", "-p", "opencode-desktop"], { ...env, IMOY_RUNE_EMBED_PLUGINS: "1" })

async function digest(path: string) {
  const hash = createHash("sha256")
  for await (const chunk of createReadStream(path)) hash.update(chunk)
  return hash.digest("hex")
}

await mkdir(out, { recursive: true })
const cliOut = join(out, "imoy-cli" + suffix)
try {
  await copyFile(cli, cliOut)
} catch (error) {
  // Windows locks the CLI while the background service runs.
  if ((error as NodeJS.ErrnoException).code !== "EBUSY" || (await digest(cli)) !== (await digest(cliOut))) throw error
}
await copyFile(join(target, "opencode-desktop" + suffix), join(out, "IMOY" + suffix))
if (process.platform === "win32") {
  const engineOut = join(out, engineName)
  await rm(engineOut, { recursive: true, force: true })
  if (engineBundle) await cp(engineBundle, engineOut, { recursive: true })
  await copyFile(join(desktop, "apps/desktop/assets/icon-dev/art-512.png"), join(out, "notification-icon.png"))
}
await writeFile(join(out, "imoy-cli.version"), product.version + "\n")
await copyFile(join(root, "LICENSE"), join(out, "LICENSE"))
console.log(join(out, "IMOY" + suffix))
