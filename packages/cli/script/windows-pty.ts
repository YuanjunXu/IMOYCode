import { execFileSync } from "node:child_process"
import { createHash } from "node:crypto"
import { mkdir, mkdtemp, rename, rm } from "node:fs/promises"
import path from "node:path"
import { extraction } from "../../../engine/packages/core/src/ripgrep/release"

const root = path.resolve(import.meta.dirname, "../../..")
const cache = path.join(root, ".cache/pty-tools")
const version = "0.16.0"
const zig = `zig-x86_64-windows-${version}`

async function download(url: string) {
  const response = await fetch(url, { signal: AbortSignal.timeout(300_000) })
  if (!response.ok) throw new Error(`Failed to download ${url}: ${response.status}`)
  return response.bytes()
}

async function unpack(name: string, url: string, hash: string, entry: string, mirror?: string) {
  const dest = path.join(cache, name)
  const file = path.join(dest, entry)
  if (await Bun.file(file).exists()) return file
  console.log(`Downloading ${name}`)
  const bytes = await download(url).catch((error) => {
    if (!mirror) throw error
    console.warn(`Retrying ${name} from ${mirror}`)
    return download(mirror)
  })
  if (createHash("sha256").update(bytes).digest("hex") !== hash) throw new Error(`Checksum mismatch for ${name}`)
  await mkdir(cache, { recursive: true })
  const temp = await mkdtemp(path.join(cache, name + "-"))
  try {
    const archive = path.join(temp, "download.zip")
    await Bun.write(archive, bytes)
    const { command, args } = extraction(archive, temp, "zip")
    execFileSync(command, args, { cwd: temp })
    await rm(archive)
    if (!(await Bun.file(path.join(temp, entry)).exists())) throw new Error(`Missing ${entry} in ${name}`)
    await rename(temp, dest)
  } finally {
    await rm(temp, { recursive: true, force: true })
  }
  return file
}

async function compiler() {
  const installed = Bun.which("zig")
  if (installed && execFileSync(installed, ["version"], { encoding: "utf8" }).trim() === version) return installed
  return unpack(
    zig,
    `https://ziglang.org/download/${version}/${zig}.zip`,
    "68659eb5f1e4eb1437a722f1dd889c5a322c9954607f5edcf337bc3684a75a7e",
    `${zig}/zig.exe`,
    `https://zig.linus.dev/zig/${zig}.zip`,
  )
}

async function libc(exe: string) {
  if (process.env.ZIG_LIBC) return process.env.ZIG_LIBC
  const config = execFileSync(exe, ["libc"], { encoding: "utf8" }).replaceAll("\r\n", "\n")
  // MSVC 14.52 的头文件需要 Clang 22，Zig 0.16 内置的是 Clang 21。
  const include = /^sys_include_dir=.*\\MSVC\\14\.(\d+)\..+$/im.exec(config)
  if (!include || Number(include[1]) < 52) return
  const hash = "e6d9cc5f0750cbc40a6b2468991c57ed0044fa2e242295a6d51bc02d72502b05"
  const header = await unpack(
    "msvc-14.51.36231",
    `https://download.visualstudio.microsoft.com/download/pr/a62262cf-b9f6-4770-9454-7372ad8fcec0/${hash}/Microsoft.VC.14.51.CRT.Headers.base.vsix`,
    hash,
    "Contents/VC/Tools/MSVC/14.51.36231/include/vcruntime.h",
  )
  const file = path.join(cache, "libc.txt")
  await Bun.write(file, config.replace(include[0], "sys_include_dir=" + path.dirname(header)))
  return file
}

export async function buildWindowsPty() {
  if (process.platform !== "win32" || process.arch !== "x64") throw new Error("请在 Windows x64 上编译持久终端")
  const exe = await compiler()
  const target = "x86_64-pc-windows-msvc"
  const out = path.resolve(process.env.CARGO_TARGET_DIR || path.join(root, ".cache/pty"))
  execFileSync(
    "cargo",
    ["build", "--locked", "--release", "--bin", "opencode-pty", "--target", target, "--target-dir", out],
    {
      cwd: path.join(root, "engine/packages/process-daemon"),
      stdio: "inherit",
      env: {
        ...process.env,
        PATH: path.dirname(exe) + path.delimiter + process.env.PATH,
        ZIG_LIBC: await libc(exe),
        OPENCODE_ZIG_CPU: "baseline",
        RUSTFLAGS: [process.env.RUSTFLAGS, "-C target-feature=+crt-static"].filter(Boolean).join(" "),
      },
    },
  )
  return path.join(out, target, "release/opencode-pty.exe")
}
