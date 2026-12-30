import type { OpenCode } from "@opencode/sdk"

export { FlagResolve } from "@opencode/core/flag/resolve"

type Client = Pick<OpenCode.Interface, "experimental" | "location">
type ConfigUpdate = NonNullable<Parameters<Client["experimental"]["config"]["update"]>[0]>
export type FlagPatch = NonNullable<ConfigUpdate["experimental"]>

export async function updateFlags(client: Client, experimental: FlagPatch) {
  await client.experimental.config.update({ experimental })
  await client.location.reload()
}
