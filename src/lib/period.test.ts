import { describe, expect, test } from "bun:test"

import type { PeriodRange, PeriodReturn } from "@/api/portfolio"
import { describePeriod, rangeItems, seriesStart } from "./period"

function ret(range: PeriodRange, from: string, clamped = false): PeriodReturn {
  return {
    range,
    from,
    to: "2026-12-06",
    clamped,
    gain: null,
    twrPct: null,
    estimated: false,
  }
}

const returns = [
  ret("1D", "2026-12-03"),
  ret("1M", "2026-11-06"),
  ret("1Y", "2025-12-06", true),
  ret("All", "2026-03-13"),
]

describe("seriesStart", () => {
  test("is the day after All's start", () => {
    expect(seriesStart(returns)).toBe("2026-03-14")
  })
})

describe("describePeriod", () => {
  const start = "2026-03-14"

  test("1D names the day of the close it compares with", () => {
    const thursday = new Intl.DateTimeFormat(undefined, {
      weekday: "short",
    }).format(new Date(2026, 11, 3))
    expect(describePeriod(returns[0], { start })).toBe(
      `since ${thursday} close`
    )
  })

  test("a calendar range is named in words", () => {
    expect(describePeriod(returns[1], { start })).toBe("past month")
  })

  test("All and a clamped range name the start", () => {
    const date = new Intl.DateTimeFormat(undefined, {
      dateStyle: "medium",
    }).format(new Date(2026, 2, 14))
    expect(describePeriod(returns[3], { start })).toBe(`since ${date}`)
    expect(describePeriod(returns[2], { start, since: "first buy" })).toBe(
      `since first buy, ${date}`
    )
  })
})

describe("rangeItems", () => {
  test("disables clamped ranges except All when asked", () => {
    const items = rangeItems(returns, true)
    expect(items.map((i) => i.value)).toEqual([
      "1D",
      "1W",
      "1M",
      "3M",
      "6M",
      "YTD",
      "1Y",
      "3Y",
      "5Y",
      "All",
    ])
    expect(items.find((i) => i.value === "1Y")?.disabled).toBe(true)
    expect(items.find((i) => i.value === "1M")?.disabled).toBe(false)
    expect(items.find((i) => i.value === "All")?.disabled).toBe(false)
  })

  test("keeps every range when not asked", () => {
    expect(rangeItems(returns, false).some((i) => i.disabled)).toBe(false)
  })
})
