import { expect, test } from "bun:test"
import { testRender, useRenderer } from "@opentui/solid"
import { createSignal } from "solid-js"
import {
  addDefaultParsers,
  CodeRenderable,
  MarkdownRenderable,
  TextRenderable,
  type MarkdownCodeBlockRenderer,
  type Renderable,
} from "@opentui/core"
import parsers from "../../../src/parsers-config"
import { ConfigProvider } from "../../../src/config"
import { ThemeProvider } from "../../../src/context/theme"
import { PluginContext, type usePlugin } from "../../../src/plugin/context"
import { createMarkdownRenderer } from "../../../src/plugin/markdown"
import { Answer } from "../../../src/feature-plugins/prompt/btw"
import { ReasoningBody } from "../../../src/routes/session/message-parts"
import { createTimelineAnchors } from "../../../src/routes/session/anchors"
import { context } from "../../../src/routes/session/render-context"
import { emptyThemeSource } from "../../fixture/fixture"
import { waitForHighlightedFrame } from "../../fixture/frame"
import { renderLocal } from "../../fixture/local"
import { TestTuiContexts } from "../../fixture/tui-environment"
import { createTuiResolvedConfig } from "../../fixture/tui-runtime"

const thought = "## Plan\n\n| step | risk |\n| --- | --- |\n| check | low |\n\n```ts\nconst probe = 1\n```"

function kinds(node: Renderable): string[] {
  const own =
    node instanceof MarkdownRenderable ? ["markdown"] : node instanceof CodeRenderable ? [`code:${node.filetype}`] : []
  return [...own, ...node.getChildren().flatMap((child) => kinds(child as Renderable))]
}

const equation = "Energy is $E=mc^2$.\n\n$$\na^2 + b^2 = c^2\n$$"

function mathRenderers() {
  const renderer = useRenderer()
  const math: MarkdownCodeBlockRenderer = () => new TextRenderable(renderer, { content: "[DISPLAY MATH]", height: 1 })
  return {
    markdown: createMarkdownRenderer(() => [{ math }]),
    inlineMath: () => (tex: string) => "<" + tex.toUpperCase() + ">",
  } as unknown as ReturnType<typeof usePlugin>
}

async function renderReasoning(content: string, math = false) {
  addDefaultParsers(parsers.parsers)
  const [mode, setMode] = createSignal<"source" | "rendered">("rendered")
  const config = createTuiResolvedConfig({ animations: false })
  const app = await testRender(
    () => (
      <TestTuiContexts>
        <ConfigProvider config={config}>
          <ThemeProvider mode="dark" source={emptyThemeSource}>
            <PluginContext.Provider value={math ? mathRenderers() : undefined}>
              <context.Provider
                value={{
                  width: 60,
                  terminal: { width: 60, height: 20 },
                  sessionID: "fixture",
                  anchors: createTimelineAnchors(),
                  groupExpanded: () => false,
                  setGroupExpanded: () => {},
                  thinkingMode: () => "show",
                  markdownMode: mode,
                  groupExploration: () => true,
                  legacyTurns: () => false,
                  diffWrapMode: () => "word",
                  models: () => [],
                  messageIndex: () => undefined,
                  config,
                  mutatePending: async () => true,
                  pendingDelivery: () => undefined,
                  find: { pattern: () => undefined, current: () => undefined, counted: () => {}, located: () => {} },
                }}
              >
                <ReasoningBody content={content} streaming={false} sourceStreaming={false} />
              </context.Provider>
            </PluginContext.Provider>
          </ThemeProvider>
        </ConfigProvider>
      </TestTuiContexts>
    ),
    { width: 60, height: 20 },
  )
  app.renderer.start()
  return { app, setMode }
}

test("reasoning follows the markdown setting, also when it changes", async () => {
  const { app, setMode } = await renderReasoning(thought)
  try {
    // Rendered: native Markdown, as answers draw it (grid table, concealed heading and fence markers).
    // Source: the highlighted Markdown source in a code view. Each row switches the setting at runtime.
    for (const [setting, view, shown, hidden] of [
      ["rendered", ["markdown"], ["┌", "│ check ", "Plan", "const probe = 1"], ["## Plan", "| --- |", "```"]],
      ["source", ["code:markdown"], ["## Plan", "| --- | --- |", "```ts", "const probe = 1"], ["┌"]],
      ["rendered", ["markdown"], ["┌", "check"], ["## Plan", "```"]],
    ] as const) {
      setMode(setting)
      const frame = await waitForHighlightedFrame(app, (frame) => shown.every((text) => frame.includes(text)))
      expect(kinds(app.renderer.root).filter((kind) => kind === "markdown" || kind === "code:markdown")).toEqual([
        ...view,
      ])
      for (const text of hidden) expect(frame).not.toContain(text)
    }
  } finally {
    app.renderer.destroy()
  }
})

test("reasoning renders inline and display math through plugin renderers", async () => {
  const { app, setMode } = await renderReasoning(equation, true)
  try {
    const rendered = await waitForHighlightedFrame(
      app,
      (frame) => frame.includes("Energy is <E=MC^2>.") && frame.includes("[DISPLAY MATH]"),
    )
    expect(rendered).not.toContain("a^2 + b^2 = c^2")

    setMode("source")
    const source = await waitForHighlightedFrame(
      app,
      (frame) => frame.includes("$E=mc^2$") && frame.includes("$$") && frame.includes("a^2 + b^2 = c^2"),
    )
    expect(source).not.toContain("[DISPLAY MATH]")
  } finally {
    app.renderer.destroy()
  }
})

test("/btw renders inline and display math in the answer dialog", async () => {
  addDefaultParsers(parsers.parsers)
  await using app = await renderLocal()
  app.dialog.replace(() => {
    const plugins = mathRenderers()
    return <Answer question="Energy" answer={equation} markdown={plugins.markdown} inlineMath={plugins.inlineMath} />
  })
  app.renderer.start()
  const frame = await waitForHighlightedFrame(
    app,
    (frame) => frame.includes("Energy is <E=MC^2>.") && frame.includes("[DISPLAY MATH]"),
  )
  expect(frame).not.toContain("a^2 + b^2 = c^2")
})
