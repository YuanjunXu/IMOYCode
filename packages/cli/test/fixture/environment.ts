import os from "node:os"
import path from "node:path"

// Each isolated home gets its own XDG_CACHE_HOME, where Bun would otherwise keep its transpiler cache,
// so every spawned CLI process would transpile the source from scratch. Share one cache instead.
export const transpilerCache = path.join(os.tmpdir(), "opencode-test-transpiler-cache")

export function isolatedEnv(root: string, overrides: Record<string, string | undefined> = {}) {
  return {
    ...process.env,
    BUN_RUNTIME_TRANSPILER_CACHE_PATH: transpilerCache,
    HOME: root,
    IMOY_CLI_CONFIG_CONTENT: undefined,
    IMOY_CONFIG_CONTENT: "{}",
    IMOY_CONFIG_DIR: path.join(root, "config"),
    IMOY_DB: path.join(root, "imoy.db"),
    IMOY_DISABLE_FILEWATCHER: "true",
    IMOY_DISABLE_MODELS_FETCH: "true",
    IMOY_TEST_HOME: root,
    IMOY_HOME: undefined,
    IMOY_STATE_DIR: undefined,
    XDG_CACHE_HOME: path.join(root, "cache"),
    XDG_CONFIG_HOME: path.join(root, "xdg-config"),
    XDG_DATA_HOME: path.join(root, "data"),
    XDG_STATE_HOME: path.join(root, "state"),
    ...overrides,
  }
}
