import os from "node:os"
import path from "node:path"

export function roots() {
  const env = process.env
  const home = env.IMOY_TEST_HOME || os.homedir()
  const root = path.resolve(env.IMOY_HOME || path.join(home, ".imoy"))
  const directory = (key: string, name: string) => {
    const custom = env["IMOY_" + key + "_DIR"]
    if (custom) return path.resolve(custom)
    const xdg = env["XDG_" + key + "_HOME"]
    return !env.IMOY_HOME && xdg ? path.resolve(xdg, "imoy") : path.join(root, name)
  }
  return {
    data: directory("DATA", "data"),
    config: directory("CONFIG", "config"),
    state: directory("STATE", "state"),
    cache: directory("CACHE", "cache"),
    bin: path.join(root, "bin"),
    log: path.join(root, "logs"),
    tmp: path.join(root, "tmp"),
  }
}
