import { createMemo } from "solid-js"
import { useRenderer } from "@opentui/solid"
import type { DialogContext } from "../../ui/dialog"
import { useData } from "../../context/data"
import { DialogSelect } from "../../ui/dialog-select"
import { useClipboard } from "../../context/clipboard"
import { useToast } from "../../ui/toast"
import { useClient } from "../../context/client"
import { errorMessage } from "../../util/error"
import { DialogFork } from "./dialog-fork"
import { usePromptRestore } from "../../prompt/restore"
import { appendToSessionPrompt } from "../../component/prompt/draft-stash"

export function DialogMessage(props: { messageID: string; sessionID: string }) {
  const data = useData()
  const clipboard = useClipboard()
  const toast = useToast()
  const client = useClient()
  const renderer = useRenderer()
  const restorePrompt = usePromptRestore()
  const message = createMemo(() => data.session.message.get(props.sessionID, props.messageID))
  const pendingFiles = () => {
    const current = data.session.get(props.sessionID)?.revert
    return Boolean(current?.snapshot && current.files?.length)
  }

  function revert(dialog: DialogContext, mode: "all" | "messages") {
    const value = message()
    const { sessionID, messageID } = props
    const blocked = () => {
      if (mode === "all" || !pendingFiles()) return false
      toast.show({
        variant: "warning",
        message: "Replacing the pending revert would restore files. Send a message or run /redo first.",
      })
      return true
    }
    dialog.clear()
    if (blocked()) return
    void (async () => {
      const restored = value?.type === "user" ? await restorePrompt(value) : undefined
      // Restoring attachments can yield while another terminal stages a file revert.
      if (blocked()) return
      await client.api.session.revert.stage(
        mode === "messages" ? { sessionID, messageID, files: false } : { sessionID, messageID },
      )
      if (restored) appendToSessionPrompt(sessionID, restored, renderer.widthMethod)
    })().catch((error) => toast.show({ message: errorMessage(error), variant: "error", duration: 5000 }))
  }

  return (
    <DialogSelect
      title="Message Actions"
      searchInTitle
      titlePlaceholder="Search actions"
      options={[
        {
          title: "Jump to",
          value: "message.jump",
          description: "view message in session",
          onSelect: (dialog) => dialog.clear(),
        },
        {
          title: "Revert",
          value: "session.revert",
          description: "undo messages and file changes",
          onSelect: (dialog) => revert(dialog, "all"),
        },
        {
          title: "Revert (keep files)",
          value: "session.revert.keep-files",
          description: pendingFiles() ? "file revert pending" : "undo messages only",
          onSelect: (dialog) => revert(dialog, "messages"),
        },
        {
          title: "Copy",
          value: "message.copy",
          description: "message text to clipboard",
          onSelect: async (dialog) => {
            const value = message()
            if (!value) return
            const text =
              value.type === "user"
                ? value.text
                : value.type === "assistant"
                  ? value.content
                      .filter((content) => content.type === "text")
                      .map((content) => content.text)
                      .join("\n")
                  : "text" in value
                    ? value.text
                    : ""
            try {
              await clipboard.write(text)
              dialog.clear()
            } catch (error) {
              toast.error(error)
            }
          },
        },
        {
          title: "Fork",
          value: "session.fork",
          description: "create a new session",
          onSelect: (dialog) => {
            const value = message()
            if (!value || value.type !== "user") return
            dialog.replace(() => <DialogFork sessionID={props.sessionID} messageID={props.messageID} />)
          },
        },
      ]}
    />
  )
}
