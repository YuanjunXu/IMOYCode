import { createMemo, createSignal, onMount } from "solid-js"
import type { ConfigFlag } from "@opencode/schema/config/flag"
import { useConfig, useNewDesigns } from "../config"
import { flagEnabled, flagState } from "../config/flag"
import { useClient } from "../context/client"
import { useData } from "../context/data"
import { useLocation } from "../context/location"
import { useTuiApp } from "../context/runtime"
import { DIALOG_LIST_INSET } from "../ui/dialog"
import { DialogSelect } from "../ui/dialog-select"
import { useTheme } from "../context/theme"
import { useToast } from "../ui/toast"

type Experiment = {
  title: string
  description: string
  default?: boolean
} & ({ id: "side_threads" | "tool_updates"; server: true } | { id: string; server?: false; flag?: ConfigFlag.Key })

// In-flight features anyone can opt into. Each entry is temporary: an
// experiment either graduates (delete the entry, make the behavior
// unconditional) or dies (delete the entry and the branch it gated).
export const experiments: Experiment[] = [
  {
    id: "new-designs",
    title: "New designs",
    description: "Preview the new TUI designs",
    default: true,
  },
  {
    id: "client-mcp",
    title: "TUI tools",
    description: "Let the agent open terminals in this TUI (requires server support)",
  },
  {
    id: "session-find",
    title: "Find in session",
    description: "Search the open session's messages with /find or <leader>f",
  },
  {
    id: "compaction_fold",
    title: "Fold compactions",
    description: "Show a finished compaction as one line that opens its summary",
  },
  {
    id: "terminal-results",
    title: "Terminal result badges",
    description: "Report unread completions and errors to terminals that support OSC 7501",
  },
  {
    id: "rich_media",
    title: "Rich media",
    description: "Inline video, a fullscreen media viewer and picture-in-picture",
    flag: "rich_media",
  },
  {
    id: "side_threads",
    title: "Side threads",
    description: "Ask follow-ups with /btw or /side. Changes reload the server. 旁支对话",
    server: true,
  },
  {
    id: "tool_updates",
    title: "Dynamic tool updates",
    description: "Send tool changes in place on supported models. Changes reload the server. 动态工具更新",
    server: true,
  },
]

export function DialogExperiments() {
  const config = useConfig()
  const app = useTuiApp()
  const client = useClient()
  const data = useData()
  const location = useLocation()
  const newDesigns = useNewDesigns()
  const theme = useTheme()
  const toast = useToast()
  const [selected, setSelected] = createSignal<Experiment>()
  const [saving, setSaving] = createSignal(false)

  onMount(() => {
    void data.location.flags.sync(location.ref).catch(toast.error)
  })

  const enabled = (experiment: Experiment) => {
    if (experiment.server) return data.location.flags.list(location.ref)?.[experiment.id]
    return experiment.flag
      ? flagEnabled(experiment.flag, config.data.experimental, app.channel)
      : (config.data.experimental?.[experiment.id] ?? experiment.default ?? false) === true
  }

  const options = createMemo(() =>
    experiments.flatMap((experiment) => {
      const value = enabled(experiment)
      if (value === undefined) return []
      return [
        {
          title: experiment.title,
          searchText: experiment.description,
          footer: value ? "on" : "off",
          value: experiment,
        },
      ]
    }),
  )

  // All experiments are booleans, so either direction toggles.
  async function change(experiment = selected()) {
    if (saving()) return
    if (!experiment) return
    const current = enabled(experiment)
    if (current === undefined) return
    if (
      !experiment.server &&
      experiment.flag &&
      flagState(experiment.flag, config.data.experimental, app.channel).source === "env"
    )
      return toast.show({
        message: `IMOY_FLAGS sets ${experiment.title}, so this setting cannot change it`,
        variant: "warning",
      })
    const next = !current
    setSaving(true)
    try {
      if (experiment.server) {
        const api = client.api
        const ref = location.ref
        await api.experimental.config.update({ experimental: { [experiment.id]: next } })
        await api.location.reload()
        data.location.flags.invalidate(ref)
        await data.location.flags.sync(ref)
        const actual = data.location.flags.list(ref)?.[experiment.id]
        if (actual !== next) {
          toast.show({
            message:
              actual === undefined
                ? `Could not verify ${experiment.title} after reload`
                : `IMOY_FLAGS or project configuration overrides ${experiment.title}`,
            variant: "warning",
          })
        }
        return
      }
      await config.update((draft) => {
        if (!draft.experimental || typeof draft.experimental !== "object") draft.experimental = {}
        draft.experimental[experiment.id] = next
      })
    } catch (error) {
      toast.error(error)
    } finally {
      setSaving(false)
    }
  }

  return (
    <DialogSelect
      title="Experiments"
      options={options()}
      renderFilter={experiments.length > 0}
      onMove={(option) => setSelected(option.value)}
      onSelect={(option) => void change(option.value)}
      emptyView={
        <box paddingLeft={DIALOG_LIST_INSET} paddingRight={DIALOG_LIST_INSET}>
          <text fg={theme.text.muted}>No experiments available</text>
        </box>
      }
      footerHints={experiments.length > 0 && !newDesigns() ? [{ title: "change", label: "←/→" }] : []}
      bindings={
        experiments.length > 0
          ? [
              {
                bind: "left",
                title: "Previous value",
                group: "Experiments",
                run: () => void change(),
              },
              {
                bind: "right",
                title: "Next value",
                group: "Experiments",
                run: () => void change(),
              },
            ]
          : []
      }
    />
  )
}
