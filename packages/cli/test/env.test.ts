import { expect, test } from "bun:test"
import { Env } from "../src/env"

test("session environment omits server credentials", () => {
  const previousPassword = process.env.IMOY_PASSWORD
  const previousLegacyPassword = process.env.IMOY_SERVER_PASSWORD
  const previousValue = process.env.IMOY_SESSION_ENV_TEST
  process.env.IMOY_PASSWORD = "password"
  process.env.IMOY_SERVER_PASSWORD = "legacy"
  process.env.IMOY_SESSION_ENV_TEST = "included"

  const environment = Env.session()

  if (previousPassword === undefined) delete process.env.IMOY_PASSWORD
  else process.env.IMOY_PASSWORD = previousPassword
  if (previousLegacyPassword === undefined) delete process.env.IMOY_SERVER_PASSWORD
  else process.env.IMOY_SERVER_PASSWORD = previousLegacyPassword
  if (previousValue === undefined) delete process.env.IMOY_SESSION_ENV_TEST
  else process.env.IMOY_SESSION_ENV_TEST = previousValue

  expect(environment.IMOY_PASSWORD).toBeUndefined()
  expect(environment.IMOY_SERVER_PASSWORD).toBeUndefined()
  expect(environment.IMOY_SESSION_ENV_TEST).toBe("included")
})
