import { describe, expect, test } from "bun:test"

import { accountBrokerLabel, AccountSchema } from "@/api/accounts"

describe("Account", () => {
  test("carries its Broker, or none before its first Import", () => {
    expect(
      AccountSchema.parse({ id: 1, name: "Main", broker: "DEGIRO" }).broker
    ).toBe("DEGIRO")
    expect(
      AccountSchema.parse({ id: 2, name: "New", broker: null }).broker
    ).toBeNull()
  })

  test("is labelled with its Broker, or as having no Imports yet", () => {
    expect(accountBrokerLabel({ id: 1, name: "Main", broker: "DEGIRO" })).toBe(
      "DEGIRO"
    )
    expect(accountBrokerLabel({ id: 2, name: "New", broker: null })).toBe(
      "No Imports yet"
    )
  })
})
