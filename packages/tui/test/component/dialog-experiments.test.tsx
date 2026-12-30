/** @jsxImportSource @opentui/solid */
import { InputRenderable } from "@opentui/core"
import { testRender } from "@opentui/solid"
import { onCleanup } from "solid-js"
import { expect, test } from "bun:test"
import { DialogExperiments } from "../../src/component/dialog-experiments"
import { ConfigProvider, type Info } from "../../src/config"
import { flagEnabled } from "../../src/config/flag"
import { ClientProvider } from "../../src/context/client"
import { DataProvider } from "../../src/context/data"
import { LocationProvider } from "../../src/context/location"
import { createApi, createEventStream, createFetch, directory, json, type FetchHandler } from "../fixture/tui-client"
import { Keymap } from "../../src/context/keymap"
import { TuiAppProvider } from "../../src/context/runtime"
import { ThemeProvider } from "../../src/context/theme"
import { DialogProvider } from "../../src/ui/dialog"
import { Toast, ToastProvider } from "../../src/ui/toast"
import { emptyThemeSource } from "../fixture/fixture"
import { TestTuiContexts } from "../fixture/tui-environment"
import { createTuiResolvedConfig } from "../fixture/tui-runtime"

function renderDialog(info: Info, channel: string, fetch?: FetchHandler) {
  const calls = createFetch(fetch, createEventStream())
  const service = {
    get: async () => info,
    update: async (update: (draft: Info) => void) => {
      update(info)
      return info
    },
  }
  return testRender(
    () => (
      <TestTuiContexts>
        <TuiAppProvider value={{ name: "test", version: "test", channel }}>
          <ConfigProvider config={createTuiResolvedConfig(info)} service={service}>
            <ThemeProvider mode="dark" source={emptyThemeSource}>
              <Keymap.Provider>
                <ToastProvider>
                  <DialogProvider>
                    <ClientProvider api={createApi(calls.fetch)}>
                      <DataProvider directory={directory}>
                        <LocationProvider>
                          <Modal />
                        </LocationProvider>
                      </DataProvider>
                    </ClientProvider>
                  </DialogProvider>
                  <Toast />
                </ToastProvider>
              </Keymap.Provider>
            </ThemeProvider>
          </ConfigProvider>
        </TuiAppProvider>
      </TestTuiContexts>
    ),
    { width: 104, height: 36, kittyKeyboard: true },
  )
}

// Each row is a rule: on in local and dev builds, then all_flags, the config, IMOY_FLAGS, a later entry winning.
// Toggling writes the opposite of the shown value, unless IMOY_FLAGS decides it, which no setting overrides.
test.each([
  ["local", {}, "", true, false],
  ["dev", {}, "todo", true, false],
  ["latest", {}, "", false, false],
  ["latest", { all_flags: true }, "", true, false],
  ["local", { all_flags: true, rich_media: false }, "", false, false],
  ["latest", { rich_media: true }, "-all", true, false],
  ["local", { rich_media: true }, " -rich_media ", false, true],
  ["latest", { rich_media: false }, "all", true, true],
  ["latest", { rich_media: true }, "rich_media,-rich_media", false, true],
  ["latest", {}, "all,-rich_media", false, true],
] as const)("rich media in a %s build, config %j, IMOY_FLAGS=%p: %p", async (channel, experimental, flags, on, env) => {
  const info: Info = { experimental: { ...experimental } }
  const previous = process.env.IMOY_FLAGS
  process.env.IMOY_FLAGS = flags
  const app = await renderDialog(info, channel)
  try {
    await app.renderOnce()
    expect(flagEnabled("rich_media", experimental, channel)).toBe(on)
    expect(app.captureCharFrame()).toMatch(on ? /Rich media +on *$/m : /Rich media +off *$/m)

    // The filter takes focus on a timer, and leaves the entry as the one selected.
    await app.waitFor(() => app.renderer.currentFocusedRenderable instanceof InputRenderable)
    await app.mockInput.typeText("Rich media")
    await app.waitForFrame((frame) => !frame.includes("TUI tools"))
    app.mockInput.pressArrow("right")
    await app.waitForFrame((frame) =>
      env
        ? frame.includes("IMOY_FLAGS sets Rich media")
        : (on ? /Rich media +off *$/m : /Rich media +on *$/m).test(frame),
    )
    expect(info.experimental?.rich_media).toBe(env ? (experimental as Info["experimental"])?.rich_media : !on)
  } finally {
    app.renderer.destroy()
    if (previous === undefined) delete process.env.IMOY_FLAGS
    else process.env.IMOY_FLAGS = previous
  }
})

test.each([
  ["side_threads", "Side threads"],
  ["tool_updates", "Dynamic tool updates"],
] as const)("switches %s through the server and checks its effective value", async (key, title) => {
  const info: Info = {}
  const patches: unknown[] = []
  let reloads = 0
  let reads = 0
  const app = await renderDialog(info, "local", async (url, request) => {
    if (url.pathname === "/api/experimental/flag") {
      reads++
      return json({ location: { directory }, data: { [key]: reloads > 0 } })
    }
    if (url.pathname === "/api/experimental/config" && request.method === "PATCH") {
      patches.push(await request.json())
      return new Response(null, { status: 204 })
    }
    if (url.pathname === "/api/location/reload" && request.method === "POST") {
      reloads++
      return new Response(null, { status: 204 })
    }
  })
  try {
    await app.renderOnce()
    await app.waitFor(() => reads > 0)
    await app.waitForFrame((frame) => frame.includes(title), { maxPasses: 120 })
    expect(app.captureCharFrame()).toMatch(new RegExp(title + " +off *$", "m"))
    expect(app.captureCharFrame()).not.toContain(key === "tool_updates" ? "Side threads" : "Dynamic tool updates")
    await app.waitFor(() => app.renderer.currentFocusedRenderable instanceof InputRenderable)
    await app.mockInput.typeText(title)
    await app.waitForFrame((frame) => !frame.includes("TUI tools"))
    app.mockInput.pressArrow("right")
    await app.waitForFrame((frame) => new RegExp(title + " +on *$", "m").test(frame))
    app.mockInput.pressArrow("left")
    await app.waitForFrame((frame) => frame.includes("project configuration overrides"))
    expect(patches).toEqual([{ experimental: { [key]: true } }, { experimental: { [key]: false } }])
    expect(reloads).toBe(2)
    expect(reads).toBeGreaterThanOrEqual(3)
    expect(info.experimental).toBeUndefined()
  } finally {
    app.renderer.destroy()
  }
})

// The dialog's keys apply in the keymap's modal mode, which an open dialog pushes.
function Modal() {
  onCleanup(Keymap.use().mode.push("modal"))
  return <DialogExperiments />
}
