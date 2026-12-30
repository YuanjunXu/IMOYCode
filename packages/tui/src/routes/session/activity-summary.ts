import type {
  SessionMessageAssistant,
  SessionMessageAssistantReasoning,
  SessionMessageAssistantTool,
  SessionMessageInfo,
} from "@opencode/client"
import { canonicalToolName, executeCalls, subagentSessionID } from "../../util/tool-display"
import { visitEntries } from "./anchor-view"
import { instructionPaths, type PartRef, type SessionNode } from "./grouping/session"
import { reasoningContent } from "./message-parts"
import { resolvePart } from "./rows"

type Item = {
  message: SessionMessageAssistant
  part: SessionMessageAssistantReasoning | SessionMessageAssistantTool
}

type SessionRunning = (sessionID: string) => boolean

/**
 * Summary for an activity group's subtree; permission-blocked tools are left out.
 * Until something finishes, the label is the first running item's status, e.g. "Running command…".
 */
export function summarizeActivity(
  node: Extract<SessionNode, { type: "group" }>,
  message: (messageID: string) => SessionMessageInfo | undefined,
  pending: readonly PartRef[],
  closed: boolean,
  running: SessionRunning = () => false,
) {
  const items: Item[] = []
  const files = new Set<string>()
  visitEntries(node.children, (entry) => {
    if (entry.type === "message") {
      for (const path of instructionPaths(message(entry.messageID))) files.add(path)
      return
    }
    if (entry.type !== "part") return
    if (pending.some((ref) => ref.messageID === entry.ref.messageID && ref.partID === entry.ref.partID)) return
    const item = message(entry.ref.messageID)
    if (item?.type !== "assistant") return
    const part = resolvePart(item, entry.ref.partID)
    if (part?.type === "reasoning" || part?.type === "tool") items.push({ message: item, part })
  })
  return activitySummary(items, files.size, closed, running, busyLabel)
}

/** Status for a running item, independent of its details, so it doesn't flicker as they arrive. */
export function busyLabel(part: Item["part"]) {
  if (part.type === "reasoning") return "Thinking…"
  const name = canonicalToolName(part.name)
  const noun = name === "shell" ? "command" : name === "execute" ? "code" : name
  return `${part.state.status === "streaming" ? "Preparing" : "Running"} ${noun}…`
}

/**
 * Low verbosity's activity summary, e.g. "3 commands, 1 edit, 2 thoughts, 4 reads".
 * The label counts only finished work; running items are reported through `active`.
 * Code-mode `execute` counts its finished nested calls rather than itself.
 * Instructions count distinct loaded files, matching the instruction subgroup.
 * Once a later row closes the group, its thoughts count as finished, as in Medium.
 */
export function activitySummary(
  items: readonly Item[],
  instructions: number,
  closed = false,
  running: SessionRunning = () => false,
  labelForActive?: typeof busyLabel,
) {
  const counts = { command: 0, edit: 0, thought: 0, read: 0, tool: 0, instruction: instructions }
  let current: Item["part"] | undefined
  items.forEach((item) => {
    const active = isActive(item, closed, running)
    if (active) current ??= item.part
    if (item.part.type === "reasoning") {
      // Redacted-only reasoning renders nothing, so it isn't a visible thought.
      if (!active && reasoningContent(item.part)) counts.thought++
      return
    }
    const name = canonicalToolName(item.part.name)
    if (name === "execute") {
      const calls = executeCalls(
        item.part.state.status === "streaming" ? undefined : item.part.state.metadata?.toolCalls,
      ).filter((call) => call.status !== "running")
      calls.forEach((call) => {
        if (canonicalToolName(call.tool) === "read") counts.read++
        else counts.tool++
      })
      // With no finished nested calls to count, a finished execute counts as itself.
      if (calls.length === 0 && !active) counts.tool++
      return
    }
    if (active) return
    if (name === "shell") counts.command++
    else if (name === "read") counts.read++
    else if (name === "edit" || name === "write" || name === "patch") counts.edit++
    else counts.tool++
  })
  const label = Object.entries(counts)
    .filter(([, count]) => count > 0)
    .map(([name, count]) => `${count} ${name}${count === 1 ? "" : "s"}`)
    .join(", ")
  return { label: label || (current && labelForActive ? labelForActive(current) : ""), active: !!current }
}

function isActive(item: Item, closed: boolean, running: SessionRunning) {
  if (item.part.type === "reasoning")
    return !closed && item.part.time?.completed === undefined && item.message.time.completed === undefined
  if (item.part.state.status === "streaming" || item.part.state.status === "running") return true
  if (item.part.state.status !== "completed" || canonicalToolName(item.part.name) !== "subagent") return false
  const sessionID = subagentSessionID(item.part.state)
  return !!sessionID && running(sessionID)
}
