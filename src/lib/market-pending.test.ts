import { describe, expect, test } from "bun:test"

import { awaitingMarketData } from "@/lib/market-pending"

describe("awaitingMarketData", () => {
  test("while a refresh is in flight, missing figures may still arrive", () => {
    expect(awaitingMarketData({ refreshing: true, version: 3 }, 3)).toBe(true)
  })

  test("data loaded before the last refresh finished is not final yet", () => {
    expect(awaitingMarketData({ refreshing: false, version: 4 }, 3)).toBe(true)
  })

  test("data loaded after the last refresh is final", () => {
    expect(awaitingMarketData({ refreshing: false, version: 4 }, 4)).toBe(false)
  })
})
