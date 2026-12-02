import { describe, expect, test } from "bun:test"

import { enqueue, runsOf } from "@/lib/refresh-queue"

describe("refresh queue", () => {
  test("a refresh requested while none is queued runs as asked", () => {
    expect(runsOf(enqueue(undefined, { force: false }))).toEqual([
      { refresh: false },
    ])
  })

  test("refreshes requested meanwhile coalesce into one, forced if any was", () => {
    const forcedLast = enqueue(enqueue(undefined, { force: false }), {
      force: true,
    })
    const forcedFirst = enqueue(enqueue(undefined, { force: true }), {
      force: false,
    })
    expect(runsOf(forcedLast)).toEqual([{ refresh: true }])
    expect(runsOf(forcedFirst)).toEqual([{ refresh: true }])
  })

  test("commands all run in order and their forced refresh covers plain ones", () => {
    let queued = enqueue<string>(undefined, { force: false })
    queued = enqueue(queued, { command: "override ACME" })
    queued = enqueue(queued, { force: true })
    queued = enqueue(queued, { command: "override GLOBEX" })
    expect(runsOf(queued)).toEqual([
      { command: "override ACME" },
      { command: "override GLOBEX" },
    ])
  })
})
