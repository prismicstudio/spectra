import { describe, expect, test } from "bun:test"

import type { ValuePoint } from "@/api/portfolio"
import { chartRows } from "./chart-range"

describe("chartRows", () => {
  const eur = (amount: string) => ({ amount, currency: "EUR" })
  const points: ValuePoint[] = [
    {
      date: "2026-01-01",
      value: eur("100"),
      knownValue: eur("100"),
      netInvested: eur("90"),
    },
    {
      date: "2026-01-02",
      value: null,
      knownValue: eur("80"),
      netInvested: eur("90"),
    },
    {
      date: "2026-01-03",
      value: eur("110.5"),
      knownValue: eur("110.5"),
      netInvested: eur("95"),
    },
    {
      date: "2026-01-04",
      value: eur("111"),
      knownValue: eur("111"),
      netInvested: eur("95"),
    },
  ]

  test("keeps days from the start on and leaves gaps as gaps", () => {
    expect(chartRows(points, "2026-01-02")).toEqual([
      { date: "2026-01-02", value: null, partial: 80, netInvested: 90 },
      { date: "2026-01-03", value: 110.5, partial: 110.5, netInvested: 95 },
      { date: "2026-01-04", value: 111, partial: null, netInvested: 95 },
    ])
  })

  test("the partial line joins the value on both sides of a gap", () => {
    expect(chartRows(points, undefined).map((r) => r.partial)).toEqual([
      100,
      80,
      110.5,
      null,
    ])
  })

  test("keeps every day without a start", () => {
    expect(chartRows(points, undefined)).toHaveLength(4)
  })
})
