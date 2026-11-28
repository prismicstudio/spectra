import { describe, expect, test } from "bun:test"

import { toCommandError } from "@/lib/ipc"

describe("toCommandError", () => {
  test("keeps the kind and message of a core rejection", () => {
    const error = toCommandError({ kind: "conflict", message: "Taken" })

    expect(error.kind).toBe("conflict")
    expect(error.message).toBe("Taken")
    expect(error.brokers).toBeUndefined()
  })

  test("carries both Brokers of a Broker mismatch", () => {
    const error = toCommandError({
      kind: "brokerMismatch",
      message: "This export is from Test Broker, but …",
      brokers: { account: "DEGIRO", file: "Test Broker" },
    })

    expect(error.kind).toBe("brokerMismatch")
    expect(error.brokers).toEqual({ account: "DEGIRO", file: "Test Broker" })
  })

  test("turns anything else into an internal error", () => {
    const error = toCommandError("boom")

    expect(error.kind).toBe("internal")
    expect(error.message).toBe("boom")
  })
})
