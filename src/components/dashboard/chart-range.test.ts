import { describe, expect, test } from "bun:test"

import type { ValuePoint } from "@/api/portfolio"
import { chartRows } from "./chart-range"

describe("chartRows", () => {
  const eur = (amount: string) => ({ amount, currency: "EUR" })
  const day = (
    date: string,
    value: string | null,
    known: string,
    estimated = false
  ): ValuePoint => ({
    date,
    value: value === null ? null : eur(value),
    knownValue: eur(known),
    estimated,
    netInvested: eur("90"),
  })
  const points: ValuePoint[] = [
    day("2026-01-01", "100", "100"),
    day("2026-01-02", null, "80"),
    day("2026-01-03", "110.5", "110.5"),
    day("2026-01-04", "111", "111"),
    day("2026-01-05", "112", "112"),
    day("2026-01-06", "120", "120", true),
    day("2026-01-07", "121", "121"),
  ]

  test("keeps days from the start on and leaves gaps as gaps", () => {
    expect(chartRows(points, "2026-01-02").slice(0, 3)).toEqual([
      { date: "2026-01-02", value: null, estimate: 80, netInvested: 90 },
      { date: "2026-01-03", value: 110.5, estimate: 110.5, netInvested: 90 },
      { date: "2026-01-04", value: 111, estimate: null, netInvested: 90 },
    ])
  })

  test("an unknown day shows the known value, joined on both sides", () => {
    expect(chartRows(points, undefined).map((r) => r.estimate)).toEqual([
      100,
      80,
      110.5,
      null,
      112,
      120,
      121,
    ])
  })

  test("an estimated day moves from the exact line to the estimate", () => {
    const row = chartRows(points, undefined)[5]
    expect(row.value).toBeNull()
    expect(row.estimate).toBe(120)
  })

  test("keeps every day without a start", () => {
    expect(chartRows(points, undefined)).toHaveLength(7)
  })
})
