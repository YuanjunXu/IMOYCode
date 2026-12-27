#!/usr/bin/env node
// 桌面安装包只使用本地构建的 IMOY CLI。
import { execFileSync } from "node:child_process";
import { chmodSync, copyFileSync, existsSync, mkdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const { values: args } = parseArgs({
  options: {
    target: { type: "string" },
    dest: { type: "string" },
    channel: { type: "string" },
    version: { type: "string" },
    "wait-seconds": { type: "string" },
  },
});
if (!args.dest || !/^(darwin|windows|linux)-(arm64|x64)$/.test(args.target ?? "")) {
  throw new Error("Usage: fetch-cli.mjs --target <platform-arch> --dest <dir> [--version <ver>]");
}
const [platform, arch] = args.target.split("-");
const spec = { os: platform === "windows" ? "win32" : platform, lipo: arch === "arm64" ? "arm64" : "x86_64" };
const root = join(dirname(fileURLToPath(import.meta.url)), "../../cli/dist", "cli-" + args.target);
const local = process.env.IMOY_RUNE_CLI_BIN?.trim();
const bin = local || join(root, "bin", spec.os === "win32" ? "imoy.exe" : "imoy");
if (!existsSync(bin)) throw new Error("Build the IMOY CLI first or set IMOY_RUNE_CLI_BIN. Missing " + bin);
const version = local
  ? args.version || process.env.IMOY_CLI_VERSION || process.env.IMOY_RUNE_VERSION
  : JSON.parse(readFileSync(join(root, "package.json"), "utf8")).version;
if (!version) throw new Error("Set IMOY_CLI_VERSION for the supplied IMOY CLI.");
stageBinary(bin, args.dest, spec, version);

function stageBinary(sourceBin, destDir, spec, version) {
  mkdirSync(destDir, { recursive: true });
  const destName = spec.os === "win32" ? "imoy-cli.exe" : "imoy-cli";
  const destBin = join(destDir, destName);
  const destVer = join(destDir, "imoy-cli.version");
  copyFileSync(sourceBin, destBin);
  if (spec.os !== "win32" && process.platform !== "win32") {
    chmodSync(destBin, 0o755);
  }
  const size = statSync(destBin).size;
  if (size === 0) {
    throw new Error(`Bundled CLI is empty: ${destBin}`);
  }
  if (spec.os === "darwin" && process.platform === "darwin") {
    const actualArch = execFileSync("lipo", ["-archs", destBin], { encoding: "utf8" }).trim();
    if (actualArch !== spec.lipo) {
      throw new Error(`Bundled CLI arch '${actualArch}', expected '${spec.lipo}'`);
    }
    execFileSync("codesign", ["--force", "--sign", "-", destBin], { stdio: "inherit" });
  }
  writeFileSync(destVer, `${version}\n`, "utf8");
  console.error(`fetch-cli: staged ${destBin} (${version}, ${size} bytes)`);
}
