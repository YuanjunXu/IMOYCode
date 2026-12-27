import { execFileSync } from "node:child_process"
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { basename, dirname, join, resolve } from "node:path"

export const root = resolve(import.meta.dir, "../..")
export const engine = join(root, "engine/packages")
export const output = join(root, "dist/maintenance")

export function runBun(cwd: string, ...args: string[]) {
  execFileSync(process.execPath, args, { cwd, stdio: "inherit" })
}

// 临时脚本从 script/node_modules 解析工作区依赖。
export async function temporary<T>(run: (dir: string) => Promise<T>) {
  const cache = join(root, "script/.cache")
  mkdirSync(cache, { recursive: true })
  const parent = realpathSync(cache)
  const dir = mkdtempSync(join(parent, "maintenance-"))
  try {
    return await run(dir)
  } finally {
    const resolved = realpathSync(dir)
    if (resolved !== dir || dirname(resolved) !== parent || !basename(resolved).startsWith("maintenance-")) {
      throw new Error("临时目录路径发生变化 " + dir)
    }
    rmSync(dir, { recursive: true, maxRetries: 3 })
  }
}

export function files(dir: string) {
  if (!existsSync(dir)) return []
  return readdirSync(dir, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => join(entry.parentPath, entry.name).slice(dir.length + 1))
    .sort()
}

export function compare(source: string, target: string) {
  const paths = new Set([...files(source), ...files(target)])
  if (!paths.size) throw new Error("没有可核对的文件 " + source)
  const diff = [...paths].filter((file) => {
    const a = join(source, file)
    const b = join(target, file)
    return !existsSync(a) || !existsSync(b) || !readFileSync(a).equals(readFileSync(b))
  })
  if (diff.length) throw new Error("生成内容与 " + target + " 不同\n" + diff.join("\n"))
}

// 仅写入生成目录，按文件比较可避免重复改写。
export function publish(source: string, target: string) {
  const paths = files(source)
  if (!paths.length) throw new Error("缺少生成结果 " + source)
  for (const file of paths) {
    const dst = join(target, file)
    const content = readFileSync(join(source, file))
    if (existsSync(dst) && content.equals(readFileSync(dst))) continue
    mkdirSync(dirname(dst), { recursive: true })
    writeFileSync(dst, content)
  }
  console.log(`已生成 ${paths.length} 个文件，目录为 ${target}`)
}
