import { Model, Provider } from "@opencode/plugin"
import { expect, test } from "bun:test"
import { mappedVariants } from "../mapping"
import { protocol } from "../rules"

const name = Model.ID.make("gpt-6.3-astra")
const custom = Model.Info.default(Provider.ID.make("custom"), name)
const low = Model.VariantID.make("low")
const high = Model.VariantID.make("high")
const source: Model.Info = {
  ...Model.Info.default(Provider.ID.openai, name),
  variants: [low, high].map((id) => ({
    id,
    settings: { reasoningEffort: id, baseURL: "https://source.invalid", provider: "source" },
    headers: { "X-Source": "source" },
    body: { metadata: { origin: "source" } },
  })),
}

test("模板只提供思考参数，Chat 不继承 Responses 的附加选项", () => {
  const mapped = mappedVariants("chat", custom, "responses", source)
  expect(mapped).toEqual([
    { id: low, settings: { reasoningEffort: low } },
    { id: high, settings: { reasoningEffort: high } },
  ])
  expect(source.variants[0]?.headers).toEqual({ "X-Source": "source" })
  expect(custom.variants).toEqual([])
})

test("已有网关参数、档位子集与未知协议保持原状", () => {
  const variants = [low, high].map((id) => ({ id, settings: { reasoningEffort: id, customOption: "keep" } }))
  expect(mappedVariants("chat", { ...custom, variants }, "responses", source)).toBeUndefined()
  expect(mappedVariants("chat", { ...custom, variants: [{ id: low }] }, "responses", source)).toBeUndefined()
  expect(mappedVariants("messages", custom, "responses", source)).toBeUndefined()
  expect(protocol("other/openai")).toBeUndefined()
})

test("普通中转不推断特殊运行模式，保留已有的持久模式映射", () => {
  const persistent = { id: Model.VariantID.make("persistent"), settings: { reasoningEffort: "disabled" } }
  const ultra = { id: Model.VariantID.make("ultra"), settings: { reasoningEffort: "max" } }
  const catalog = { ...source, variants: [...source.variants, persistent, ultra] }
  expect(mappedVariants("responses", custom, "responses", catalog)?.map((v) => v.id)).toEqual([low, high])
  expect(mappedVariants("responses", { ...custom, variants: catalog.variants }, "responses", catalog)).toBeUndefined()
})
