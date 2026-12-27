import { expect, test } from "bun:test"
import { Commands } from "../src/commands/commands"
import { renderHelp } from "./fixture/help"

test("IMOY 的命令行不提供上游安装管理命令", async () => {
  const help = await renderHelp(["--help"])
  expect(help.stdout).toContain("imoy")
  expect(Commands.commands).not.toHaveProperty("upgrade")
  expect(Commands.commands).not.toHaveProperty("uninstall")
})
