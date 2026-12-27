import { readFile } from "node:fs/promises"
import { resolve } from "node:path"
import sharp from "sharp"

const packages = resolve(import.meta.dir, "../packages")
const assets = resolve(packages, "desktop/apps/desktop/assets")
const web = resolve(packages, "desktop/apps/web/pwa/icons")
const source = (name: string) => readFile(resolve(packages, "design/brand", name), "utf8")
const normal = await source("imoy.svg")
const small = await source("imoy-small.svg")
const background = "#16161a"

async function output(path: string, bytes: Buffer) {
  const file = Bun.file(path)
  if ((await file.exists()) && bytes.equals(await file.bytes())) return
  await Bun.write(file, bytes)
}

// 按目标像素直接栅格化，避免缩放模糊字形。
function icon(size: number) {
  const svg = (size < 24 ? small : normal).replace("<svg ", `<svg width="${size}" height="${size}" `)
  return sharp(Buffer.from(svg))
}

async function square(size: number, scale = 1) {
  const inset = Math.round((size * (1 - scale)) / 2)
  return icon(size - inset * 2)
    .flatten({ background })
    .extend({ top: inset, bottom: inset, left: inset, right: inset, background })
    .png()
    .toBuffer()
}

async function dock(size: number) {
  const inset = Math.round((size * 100) / 1024)
  const offset = Math.round((size * 12) / 1024)
  const art = await icon(size - 2 * inset)
    .png()
    .toBuffer()
  const canvas = await sharp(art)
    .extend({ left: inset, right: inset, top: inset + offset, bottom: inset - offset, background: "#0000" })
    .png()
    .toBuffer()
  const shadow = await sharp(canvas).blur(Math.max(0.3, offset)).linear([0, 0, 0, 0.35], [0, 0, 0, 0]).png().toBuffer()
  return sharp(shadow)
    .composite([{ input: art, left: inset, top: inset }])
    .png()
    .toBuffer()
}

const sizes = [16, 20, 22, 24, 32, 40, 48, 64, 96, 128, 256, 512]
const images = new Map(await Promise.all(sizes.map(async (size) => [size, await icon(size).png().toBuffer()] as const)))
const png = (size: number) => images.get(size)!

function windowsIcon() {
  // Bun 编译的 CLI 在部分 Windows 外壳中只使用首个图层。
  const slots = sizes.filter((size) => size !== 22 && size <= 256).reverse()
  const header = Buffer.alloc(6 + slots.length * 16)
  header.writeUInt16LE(1, 2)
  header.writeUInt16LE(slots.length, 4)
  let offset = header.length
  for (const [i, size] of slots.entries()) {
    const entry = 6 + i * 16
    header[entry] = header[entry + 1] = size === 256 ? 0 : size
    header.writeUInt16LE(1, entry + 4)
    header.writeUInt16LE(32, entry + 6)
    header.writeUInt32LE(png(size).length, entry + 8)
    header.writeUInt32LE(offset, entry + 12)
    offset += png(size).length
  }
  return Buffer.concat([header, ...slots.map(png)])
}

function chunk(tag: string, data: Buffer) {
  const header = Buffer.alloc(8)
  header.write(tag)
  header.writeUInt32BE(data.length + 8, 4)
  return Buffer.concat([header, data])
}

const slots = {
  icp4: 16,
  icp5: 32,
  icp6: 64,
  ic07: 128,
  ic08: 256,
  ic09: 512,
  ic10: 1024,
  ic11: 32,
  ic12: 64,
  ic13: 256,
  ic14: 512,
}
const mac = new Map(
  await Promise.all([...new Set(Object.values(slots))].map(async (size) => [size, await dock(size)] as const)),
)
const icns = chunk("icns", Buffer.concat(Object.entries(slots).map(([tag, size]) => chunk(tag, mac.get(size)!))))
const ico = windowsIcon()

for (const name of ["icon", "icon-dev", "icon-prod"]) {
  const dir = resolve(assets, name)
  const base = name === "icon" ? dir : resolve(dir, "icon")
  await output(base + ".ico", ico)
  await output(base + ".icns", icns)
  await output(resolve(dir, "art-512.png"), png(512))
  for (const size of [16, 22, 24, 32, 48, 64, 128, 256]) {
    await output(resolve(dir, `linux/${size}.png`), png(size))
  }
  if (name !== "icon") {
    for (const size of [32, 64, 128]) await output(resolve(dir, `${size}x${size}.png`), png(size))
    await output(resolve(dir, "128x128@2x.png"), png(256))
    await output(resolve(dir, "icon.png"), png(512))
  }
  if (name === "icon-prod") await output(resolve(dir, "icon.icon/Assets/icon.png"), await square(1024))
  else await output(resolve(dir, "icon-1024.png"), mac.get(1024)!)
}

for (const size of [32, 96]) await output(resolve(web, `favicon-${size}.png`), png(size))
for (const size of [192, 512]) {
  await output(resolve(web, `icon-${size}.png`), await icon(size).png().toBuffer())
  await output(resolve(web, `maskable-${size}.png`), await square(size, 0.84))
}
await output(resolve(web, "apple-touch-icon.png"), await square(180))
