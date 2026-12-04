import { describe, expect, test } from "bun:test"

import { toCommandError } from "@/lib/ipc"

describe("toCommandError", () => {
  test("keeps the kind and message of a core rejection", () => {
    const error = toCommandError({ kind: "conflict", message: "Taken" })

    expect(error.kind).toBe("conflict")
    expect(error.message).toBe("Taken")
  })

  test("keeps the core's message of a Broker mismatch", () => {
    const message =
      "This is a Test Broker export, but Main is a DEGIRO Account. Import it into a Test Broker Account, or choose an export from DEGIRO."
    const error = toCommandError({ kind: "brokerMismatch", message })

    expect(error.kind).toBe("brokerMismatch")
    expect(error.message).toBe(message)
  })

  test("turns anything else into an internal error", () => {
    const error = toCommandError("boom")

    expect(error.kind).toBe("internal")
    expect(error.message).toBe("boom")
  })
})
