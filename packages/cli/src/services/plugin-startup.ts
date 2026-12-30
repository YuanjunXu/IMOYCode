import type { OpenCodeClient } from "@opencode/client"
import { EOL } from "node:os"
import { Duration, Effect, Schedule, Schema } from "effect"

export class PluginsNotLoadedError extends Schema.TaggedError<PluginsNotLoadedError>()("PluginsNotLoadedError", {
  directory: Schema.String,
  timeout: Schema.String,
}) {
  override get message() {
    return `No plugins were active in ${this.directory} after ${this.timeout}, so the result would be incomplete`
  }
}

// 冷启动时等待首个插件激活，避免命令提前返回空目录。
export const waitForPlugins = (client: OpenCodeClient, directory: string, timeout: Duration.Input = "5 seconds") =>
  Effect.tryPromise((signal) => client.plugin.list({ location: { directory } }, { signal })).pipe(
    Effect.repeat({
      until: (plugins) => plugins.data.length > 0,
      schedule: Schedule.spaced("25 millis"),
    }),
    // 请求错误由后续读取报告。
    Effect.ignore,
    Effect.timeoutOrElse({
      duration: timeout,
      orElse: () =>
        Effect.fail(
          new PluginsNotLoadedError({ directory, timeout: Duration.format(Duration.fromInputUnsafe(timeout)) }),
        ),
    }),
  )

// 超时只写入标准错误，便于脚本识别失败。
export const reportPluginsNotLoaded = (error: PluginsNotLoadedError) =>
  Effect.sync(() => {
    process.stderr.write(error.message + EOL)
    process.exitCode = 1
  })
