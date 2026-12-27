import { iconNames as providerIconNames, type IconName as ProviderIconName } from "./provider"
import type { IconName as FileIconName } from "./file/types"

export * from "./catalog"
export { iconNames as appIconNames, appIconPath, type IconName as AppIconName } from "./app"
export { iconNames as fileIconNames } from "./file/types"
export { chooseIconName, fileIconPath } from "./file/choose-icon-name"
export { providerIconNames, type FileIconName, type ProviderIconName }

const providers = new Set<string>(providerIconNames)

export function providerIconPath(id: string) {
  return `provider-icons/${providers.has(id) ? id : "synthetic"}.svg`
}
