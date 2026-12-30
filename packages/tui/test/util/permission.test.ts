import { expect, test } from "bun:test"
import { canSavePermission, permissionAlwaysLines, permissionPresentation } from "../../src/util/permission"

test("shows the API request separately from its enclosing execute call and saved route", () => {
  const request = {
    action: "opencode_api",
    resources: ["POST /api/session/ses_1/prompt"],
    save: ["POST /api/session/*/prompt"],
    metadata: {
      input: {
        method: "POST",
        url: "opencode:///api/session/ses_1/prompt?location[directory]=%2Fwork",
        directory: "/work",
        body: '{"text":"你好"}',
      },
    },
    input: { code: "outer script" },
  }
  expect(permissionPresentation(request, (dir) => "." + dir)).toMatchObject({
    title: "访问 IMOY 内部 API",
    lines: ["请求　POST /api/session/ses_1/prompt", "目录　./work", '请求摘要　{"text":"你好"}'],
  })
  expect(permissionAlwaysLines(request)).toEqual(["在此项目中始终允许以下 API 路由", "- POST /api/session/*/prompt"])
  expect(canSavePermission(request)).toBe(true)
  for (const save of [
    [],
    ["*"],
    ["POST *"],
    ["git status"],
    ["POST /api/*"],
    ["GET /api/session/*/prompt"],
    ["POST /api/session/*/interrupt"],
    ["POST /api/session/*/prompt", "POST /api/session"],
  ])
    expect(canSavePermission({ ...request, save })).toBe(false)
  expect(canSavePermission({ ...request, resources: ["GET /api/model/list"], save: ["GET /api/model*"] })).toBe(true)
  expect(canSavePermission({ ...request, resources: ["GET /api/model"], save: ["GET /api/model*"] })).toBe(true)
  expect(canSavePermission({ action: "shell", save: ["git status"] })).toBe(true)
  expect(permissionPresentation({ action: request.action, resources: ["GET /api/info"] }).lines).toEqual([
    "请求　GET /api/info",
  ])
})

test("uses session-specific targets and a bounded message preview", () => {
  const details = permissionPresentation({
    action: "opencode_session_prompt",
    resources: ["ses_other"],
    metadata: { input: { sessionID: "ses_other", text: "a".repeat(501) } },
  })
  expect(details.title).toBe("向其他会话发送消息")
  expect(details.lines).toEqual(["会话　ses_other", "消息摘要　" + "a".repeat(500) + "…"])
  expect(
    permissionPresentation({
      action: "opencode_session_move",
      resources: ["/repo"],
      metadata: { input: { sessionID: "ses_other", directory: "/repo" } },
    }).lines,
  ).toEqual(["会话　ses_other", "目录　/repo"])
})

test("preserves permission roots and self-contained metadata", () => {
  expect(permissionPresentation({ action: "external_directory", resources: ["/*"] }).title).toBe(
    "Access external directory /",
  )
  expect(permissionPresentation({ action: "external_directory", resources: ["C:/*"] }).title).toBe(
    "Access external directory C:/",
  )
  expect(
    permissionPresentation({ action: "webfetch", resources: [], metadata: { url: "https://example.com" } }),
  ).toMatchObject({
    title: "WebFetch https://example.com",
    lines: ["URL: https://example.com"],
  })
  expect(permissionPresentation({ action: "websearch", resources: [], metadata: { query: "releases" } })).toMatchObject(
    {
      title: 'Web Search "releases"',
      lines: ["Query: releases"],
    },
  )
  expect(
    permissionPresentation({
      action: "artifact_publish",
      resources: ["console:opencode.ai:org_1:private"],
      metadata: {
        title: "Report",
        provider: "console",
        destination: "console:opencode.ai:org_1",
        visibility: "private",
      },
    }),
  ).toMatchObject({ title: 'Publish "Report" to console:opencode.ai:org_1 (private)', lines: [] })
})

test("a handoff previews the message and cannot save its approval", () => {
  expect(canSavePermission({ action: "handoff", save: ["*"] })).toBe(false)
  expect(
    permissionPresentation({
      action: "handoff",
      resources: ["*"],
      metadata: { message: "Add a 5-minute TTL.\nKeep the LRU cap." },
    }),
  ).toMatchObject({
    icon: "→",
    title: "Send your side questions and this message to the main session?",
    lines: ["Add a 5-minute TTL.", "Keep the LRU cap."],
  })
  expect(
    permissionPresentation({
      action: "handoff",
      resources: ["*"],
      input: { message: "Fallback from tool input" },
    }),
  ).toMatchObject({
    title: "Send your side questions and this message to the main session?",
    lines: ["Fallback from tool input"],
  })
})
