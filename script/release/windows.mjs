// Run with stock Node on a clean publishing runner, without installing project dependencies.
import { createHash, createPrivateKey, createPublicKey, sign, verify } from "node:crypto"
import { createReadStream } from "node:fs"
import { readFile, stat, writeFile } from "node:fs/promises"
import { join } from "node:path"
import { pathToFileURL } from "node:url"

const repo = "YuanjunXu/IMOYCode"
const target = "windows-x64-zst"
const product = JSON.parse(await readFile(new URL("../../package.json", import.meta.url), "utf8"))

// Windows version resources have three 16-bit components. Their packed value is
// monotonic across releases and does not depend on GitHub run IDs or retries.
function sequence(version) {
  if (!/^(0|[1-9]\d{0,4})\.(0|[1-9]\d{0,4})\.(0|[1-9]\d{0,4})$/.test(version)) {
    throw new Error(`Expected a stable major.minor.patch version, got ${version}`)
  }
  const parts = version.split(".").map(Number)
  if (parts.some((n) => n > 65535) || version === "0.0.0") throw new Error("Invalid Windows version")
  return parts.reduce((value, part) => value * 65536 + part, 0)
}

export function checkRelease(env) {
  const version = product.version
  if (env.GITHUB_REPOSITORY !== repo || env.GITHUB_REF_TYPE !== "tag" || env.GITHUB_REF_NAME !== `v${version}`) {
    throw new Error(`Expected ${repo} tag v${version} matching package.json`)
  }
  const number = sequence(version)
  if (env.PREVIOUS_TAG && number <= sequence(env.PREVIOUS_TAG.replace(/^v/, ""))) {
    throw new Error(`Release must be newer than ${env.PREVIOUS_TAG}`)
  }
  if (!/^(?!0{64}$)[0-9a-f]{64}$/.test(env.IMOY_UPDATE_PUBLIC_KEY ?? "")) {
    throw new Error("Set the IMOY_UPDATE_PUBLIC_KEY repository variable before building")
  }
  return { version, number, stem: `IMOY-${version}-windows-x64` }
}

async function digest(dir, name) {
  const file = join(dir, name)
  const { size } = await stat(file)
  if (size < 1 || size >= 2 ** 31) throw new Error(`Invalid GitHub asset size for ${name}`)
  const hash = createHash("sha256")
  for await (const chunk of createReadStream(file)) hash.update(chunk)
  return { size, sha256: hash.digest("hex") }
}

export async function signRelease(dir, env) {
  const { version, number, stem } = checkRelease(env)
  if (!env.IMOY_UPDATE_PRIVATE_KEY) throw new Error("Missing IMOY_UPDATE_PRIVATE_KEY signing secret")
  const key = createPrivateKey({
    key: Buffer.from(env.IMOY_UPDATE_PRIVATE_KEY, "base64"),
    format: "der",
    type: "pkcs8",
  })
  const pub = createPublicKey(key)
  const jwk = pub.export({ format: "jwk" })
  if (jwk.crv !== "Ed25519" || Buffer.from(jwk.x, "base64url").toString("hex") !== env.IMOY_UPDATE_PUBLIC_KEY) {
    throw new Error("The signing key does not match the public key embedded in IMOY")
  }
  const archive = `${stem}.tar.zst`
  const setup = `${stem}-setup.exe`
  const [payload, installer] = await Promise.all([digest(dir, archive), digest(dir, setup)])
  const app = "imoy"
  const artifact = "desktop"
  const channel = "stable"
  // rune_update::trust::target_signing_message includes the final NUL byte.
  const fields = [
    "rune-update-v1",
    "target",
    app,
    artifact,
    channel,
    number,
    version,
    target,
    payload.size,
    `sha256:${payload.sha256}`,
    "",
  ]
  const message = Buffer.from(fields.join("\0"))
  const signature = sign(null, message, key)
  if (!verify(null, message, pub, signature)) throw new Error("Update signature verification failed")
  const url = `https://github.com/${repo}/releases/download/v${version}/${archive}`
  const manifest = {
    schema: 1,
    app,
    artifact,
    channel,
    sequence: number,
    release: {
      version,
      rollout_percent: 100,
      required: false,
      targets: { [target]: { url, ...payload, signature: signature.toString("base64") } },
    },
  }
  await writeFile(join(dir, "latest.json"), JSON.stringify(manifest, null, 2) + "\n")
  await writeFile(join(dir, "SHA256SUMS"), `${payload.sha256}  ${archive}\n${installer.sha256}  ${setup}\n`)
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  if (process.argv[2] === "check") checkRelease(process.env)
  else if (process.argv[2] === "sign") await signRelease("dist/release", process.env)
  else throw new Error("Expected check or sign")
}
