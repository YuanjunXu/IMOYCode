const hidden = "<redacted>"
const secretFlags = new Set([
  "--answer",
  "--header",
  "--data",
  "--env",
  "--param",
  "--prompt",
  "--title",
  "-H",
  "--H",
  "-d",
  "--d",
  "-p",
  "--p",
  "--password",
  "--token",
  "--api-key",
])
const urlFlags = new Set(["--server", "--url"])

export function diagnosticUrl(value: string) {
  return value.replace(/[?#][\s\S]*$/, "?<redacted>").replace(/^((?:[\w+.-]+:)?\/\/)?[^/?#]*@/, "$1")
}

// 只处理诊断副本。解析失败时，Effect 也可能在错误消息中回显参数。
export function cliDiagnostics(argv: readonly string[]) {
  const secrets = new Set<string>()
  function mask(value: string) {
    if (value && value !== hidden) {
      secrets.add(value)
      secrets.add(JSON.stringify(value).slice(1, -1))
    }
    return hidden
  }
  function url(value: string) {
    const safe = diagnosticUrl(value)
    if (safe === value) return safe
    mask(value)
    const address = /^[^/?#]*@/.test(value) ? "//" + value : value
    const parsed = URL.parse(address, "http://localhost/")
    if (parsed?.username) mask(parsed.username)
    if (parsed?.password) mask(parsed.password)
    if (parsed?.search) {
      mask(parsed.search.slice(1))
      for (const part of parsed.searchParams.values()) mask(part)
    }
    if (parsed?.hash) mask(parsed.hash.slice(1))
    return safe
  }
  function option(flag: string, value: string) {
    if (urlFlags.has(flag)) return url(value)
    if (!secretFlags.has(flag)) return
    mask(value)
    // 解析器和 HTTP 客户端可能只报告键值对中的值。
    if (["--answer", "--header", "--env", "--param", "-H", "--H"].includes(flag)) {
      const separator = value.search(/[:=]/)
      if (separator >= 0) mask(value.slice(separator + 1).trim())
    }
    return hidden
  }
  const set = argv.findIndex((arg, i) => arg === "service" && argv[i + 1] === "set")
  const kept = set < 0 ? argv.length : set + (argv[set + 2] === "env" ? 4 : 3)
  const end = argv.indexOf("--")
  const run = argv.indexOf("run")
  const args = argv.map((arg, i) => {
    const previous = argv[i - 1]
    if (i >= kept || (end >= 0 && i > end)) return mask(arg)
    if (set >= 0 && i > set + 1 && arg.includes("=")) return mask(arg)
    const separate = option(previous, arg)
    if (separate !== undefined) return separate
    const equals = arg.indexOf("=")
    if (equals > 0) {
      const flag = arg.slice(0, equals)
      const inline = option(flag, arg.slice(equals + 1))
      if (inline !== undefined) return flag + "=" + inline
    }
    if (/^-[Hdp]./.test(arg)) return arg.slice(0, 2) + option(arg.slice(0, 2), arg.slice(2))
    if (run >= 0 && i > run && !arg.startsWith("-")) return mask(arg)
    if (/^(?:[\w+.-]+:\/\/|\/)/.test(arg)) return url(arg)
    return arg
  })

  // 优先替换长值，避免短值刚好是其前缀时泄露剩余部分。
  const values = [...secrets].sort((a, b) => b.length - a.length)
  function message(text: string) {
    for (const value of values) text = text.replaceAll(value, hidden)
    return text
  }
  return { args, message, sensitive: secrets.size > 0 }
}
