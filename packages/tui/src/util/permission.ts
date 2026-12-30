import { Locale } from "./locale"
import { canonicalToolName, finiteNumber, webSearchProviderLabel } from "./tool-display"

type Dict = Record<string, unknown>

const sessionActions = new Map([
  ["opencode_session_create", "创建会话"],
  ["opencode_session_prompt", "向其他会话发送消息"],
  ["opencode_session_rename", "重命名会话"],
  ["opencode_session_move", "移动会话"],
  ["opencode_session_interrupt", "中断会话"],
])

export type PermissionPresentation = {
  icon: string
  title: string
  lines: string[]
  diff?: string
  patch?: string
  file?: string
}

export type PermissionPresentationInput = {
  action: string
  resources: ReadonlyArray<unknown>
  metadata?: unknown
  input?: unknown
  toolMetadata?: unknown
}

export function permissionPresentation(
  source: PermissionPresentationInput,
  formatPath: (value: string) => string = (value) => value,
): PermissionPresentation {
  const action = canonicalToolName(source.action)
  const input = normalizeInput(action, source.input)
  const metadata = { ...dict(source.toolMetadata), ...dict(source.metadata) }
  const resources = source.resources.filter((item): item is string => typeof item === "string")

  if (action === "opencode_api") {
    const request = dict(metadata.input)
    const method = text(request.method)
    const path = text(request.url).split(/[?#]/, 1)[0]
    const target = resources[0] || [method, path].filter(Boolean).join(" ")
    const directory = text(request.directory)
    const body = text(request.body)
    return {
      icon: "%",
      title: "访问 IMOY 内部 API",
      lines: [
        ...(target ? [`请求　${target}`] : []),
        ...(directory ? [`目录　${formatPath(directory)}`] : []),
        ...(body ? [`请求摘要　${preview(body)}`] : []),
      ],
    }
  }

  const sessionAction = sessionActions.get(action)
  if (sessionAction) {
    const request = { ...input, ...dict(metadata.input) }
    const session = text(request.sessionID)
    const directory = text(request.directory)
    const title = text(request.title)
    const message = text(request.text) || text(request.prompt)
    return {
      icon: "→",
      title: sessionAction,
      lines: [
        ...(session ? [`会话　${session}`] : []),
        ...(directory ? [`目录　${formatPath(directory)}`] : []),
        ...resources.filter((value) => value !== session && value !== directory).map((value) => `目标　${value}`),
        ...(title ? [`标题　${preview(title)}`] : []),
        ...(message ? [`消息摘要　${preview(message)}`] : []),
      ],
    }
  }

  if (action === "edit") {
    const file = text(input.path) || resources[0] || ""
    const first = dict(Array.isArray(metadata.files) ? metadata.files[0] : undefined)
    const diff = text(first.patch) || text(first.diff) || text(metadata.diff) || undefined
    return {
      icon: "→",
      title: `Edit ${formatPath(file)}`,
      lines: [],
      diff,
      patch: diff ? undefined : text(input.patchText) || undefined,
      file,
    }
  }

  if (action === "read" || action === "list") {
    const value = text(input.path) || resources[0] || ""
    const title = action === "read" ? "Read" : "List"
    return {
      icon: "→",
      title: `${title} ${formatPath(value)}`,
      lines: value ? [`Path: ${formatPath(value)}`] : [],
    }
  }

  if (action === "glob" || action === "grep") {
    const pattern = text(input.pattern) || resources[0] || ""
    const title = action === "glob" ? "Glob" : "Grep"
    return {
      icon: "✱",
      title: `${title} "${pattern}"`,
      lines: pattern ? [`Pattern: ${pattern}`] : [],
    }
  }

  if (action === "shell") {
    const command = text(input.command)
    return {
      icon: "#",
      title: "Shell command",
      lines: command ? [`$ ${command}`] : resources.map((item) => `- ${item}`),
    }
  }

  if (action === "subagent") {
    const agent = text(input.agent) || "general"
    const description = text(input.description)
    return {
      icon: "#",
      title: `${Locale.titlecase(agent)} Subagent`,
      lines: description ? [`◉ ${description}`] : [],
    }
  }

  if (action === "webfetch") {
    const url = text(input.url) || text(metadata.url)
    return {
      icon: "%",
      title: `WebFetch ${url}`,
      lines: url ? [`URL: ${url}`] : [],
    }
  }

  if (action === "websearch") {
    const query = text(input.query) || text(metadata.query)
    const title = webSearchProviderLabel(metadata.provider)
    return {
      icon: "◈",
      title: query ? `${title} "${query}"` : title,
      lines: query ? [`Query: ${query}`] : [],
    }
  }

  if (action === "lsp") {
    const file = text(input.path)
    const operation = text(input.operation) || "request"
    const line = finiteNumber(input.line)
    const character = finiteNumber(input.character)
    const position = line !== undefined && character !== undefined ? `${line}:${character}` : undefined
    return {
      icon: "→",
      title: `LSP ${operation}${file ? ` ${formatPath(file)}${position ? `:${position}` : ""}` : ""}`,
      lines: [
        ...(input.operation ? [`Operation: ${operation}`] : []),
        ...(file ? [`Path: ${formatPath(file)}`] : []),
        ...(position ? [`Position: ${position}`] : []),
      ],
    }
  }

  if (action === "external_directory") {
    const raw = text(metadata.parentDir) || text(metadata.filepath) || resources[0] || ""
    const directory = wildcardDirectory(raw)
    return {
      icon: "←",
      title: `Access external directory ${formatPath(directory)}`,
      lines: resources.map((item) => `- ${item}`),
    }
  }

  if (action === "handoff") {
    const message = text(metadata.message) || text(input.message)
    return {
      icon: "→",
      title: "Send your side questions and this message to the main session?",
      lines: message ? message.split("\n") : [],
    }
  }

  if (action === "artifact_publish") {
    return {
      icon: "↑",
      title: `Publish "${text(metadata.title)}" to ${text(metadata.destination)} (${text(metadata.visibility)})`,
      lines: [],
    }
  }

  if (action === "doom_loop") {
    return {
      icon: "⟳",
      title: "Continue after repeated failures",
      lines: ["This keeps the session running despite repeated failures."],
    }
  }

  return {
    icon: "⚙",
    title: `Call tool ${source.action}`,
    lines: [`Tool: ${source.action}`],
  }
}

function wildcardDirectory(value: string) {
  const wildcard = value.indexOf("*")
  if (wildcard === -1) return value
  const prefix = value.slice(0, wildcard)
  if (/^[\\/]+$/.test(prefix) || /^[A-Za-z]:[\\/]$/.test(prefix)) return prefix
  return prefix.replace(/[\\/]+$/, "")
}

function preview(value: string) {
  return value.length > 500 ? value.slice(0, 500) + "…" : value
}

type SaveScope = { action: string; save?: ReadonlyArray<string>; resources?: ReadonlyArray<string> }

export function canSavePermission({ action, save, resources }: SaveScope) {
  if (!save?.length || action === "handoff") return false
  if (action !== "opencode_api") return true
  if (save.length !== 1 || resources?.length !== 1) return false
  const route = save[0]
  if (!/^(GET|POST|PATCH|PUT|DELETE) \/api\/[a-z][a-z0-9_/*-]*$/.test(route)) return false
  const target = resources[0].split("/")
  const parts = route.split("/")
  for (const [i, part] of parts.entries()) {
    if (!target[i]) return false
    if (i === parts.length - 1 && part.endsWith("*")) return part === "*" || part.slice(0, -1) === target[i]
    if (part !== "*" && part !== target[i]) return false
  }
  return parts.length === target.length
}

export function permissionAlwaysLines(input: SaveScope): string[] {
  const save = input.save ?? []
  if (input.action === "opencode_api") {
    return ["在此项目中始终允许以下 API 路由", ...save.map((item) => `- ${item}`)]
  }
  if (save.length === 1 && save[0] === "*") {
    const action = sessionActions.get(input.action)
    if (action) return [`在此项目中始终允许“${action}”操作。`]
    return [`This will always allow ${input.action} for this project.`]
  }
  return ["This will always allow the following patterns for this project.", ...save.map((item) => `- ${item}`)]
}

export function permissionOptionLabel(option: "once" | "always" | "reject" | "confirm" | "cancel") {
  if (option === "once") return "Allow once"
  if (option === "always") return "Always allow"
  if (option === "reject") return "Reject"
  if (option === "confirm") return "Confirm"
  return "Cancel"
}

function normalizeInput(action: string, value: unknown): Dict {
  const input = dict(value)
  const path = text(input.path) || text(input.filePath) || text(input.filepath)
  const agent = text(input.agent) || text(input.subagent_type)
  return {
    ...input,
    ...(["read", "edit", "list", "lsp"].includes(action) && path ? { path } : {}),
    ...(action === "subagent" && agent ? { agent } : {}),
  }
}

function dict(value: unknown): Dict {
  if (!value || typeof value !== "object" || Array.isArray(value)) return {}
  return value as Dict
}

function text(value: unknown) {
  return typeof value === "string" ? value : ""
}
