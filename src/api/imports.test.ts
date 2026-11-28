import { describe, expect, test } from "bun:test"

import { brokerMismatchMessage } from "@/api/imports"

describe("brokerMismatchMessage", () => {
  test("names the Account, its Broker and the export's Broker", () => {
    expect(
      brokerMismatchMessage("Main", { account: "DEGIRO", file: "Test Broker" })
    ).toBe(
      "This is a Test Broker export, but Main is a DEGIRO Account. Choose a Test Broker Account, or a file exported from DEGIRO."
    )
  })
})
