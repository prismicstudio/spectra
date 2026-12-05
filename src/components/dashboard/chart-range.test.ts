import { describe, expect, test } from "bun:test"

import type { ValuePoint } from "@/api/portfolio"
import { chartRows } from "./chart-range"

describe("chartRows", () => {
  const eur = (amount: string) => ({ amount, currency: "EUR" })
  const points: ValuePoint[] = [
    { date: "2026-01-01", value: eur("100"), netInvested: eur("90") },
    { date: "2026-01-02", value: null, netInvested: eur("90") },
    { date: "2026-01-03", value: eur("110.5"), netInvested: eur("95") },
  ]

  test("keeps days from the start on and leaves gaps as gaps", () => {
    expect(chartRows(points, "2026-01-02")).toEqual([
      { date: "2026-01-02", value: null, netInvested: 90 },
      { date: "2026-01-03", value: 110.5, netInvested: 95 },
    ])
  })

  test("keeps every day without a start", () => {
    expect(chartRows(points, undefined)).toHaveLength(3)
  })
})
