import { expect, test } from "bun:test"
import { fileReference } from "../src/reference"

function range(start: number, end: number, character = 0) {
  return {
    start: { line: start, character: 0 },
    end: { line: end, character },
    isEmpty: start === end && character === 0,
  }
}

test("文件引用兼容 Windows、中文和空格", () => {
  expect(fileReference("项目 A\\main.ts", range(2, 2))).toBe("@项目 A/main.ts")
})

test("单行选区以一为起点", () => {
  expect(fileReference("a.ts", range(0, 0, 2))).toBe("@a.ts#1")
  expect(fileReference("a.ts", range(2, 3))).toBe("@a.ts#3")
})

test("多行选区忽略末尾空行", () => {
  expect(fileReference("a.ts", range(2, 6))).toBe("@a.ts#3-6")
  expect(fileReference("a.ts", range(2, 6, 1))).toBe("@a.ts#3-7")
})

test("不向终端发送控制字符", () => {
  expect(fileReference("a\nb", range(0, 0))).toBeUndefined()
  expect(fileReference("a\u001bb", range(0, 0))).toBeUndefined()
})
