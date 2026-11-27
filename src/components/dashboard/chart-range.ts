import type { ValuePoint } from "@/api/portfolio"

export const RANGES = ["1M", "6M", "YTD", "1Y", "All"] as const
export type Range = (typeof RANGES)[number]

/** First ISO date shown for `range` (`YTD`: 1 January; `All`: none). */
export function rangeStart(range: Range, today: Date): string | undefined {
  const pad = (n: number) => String(n).padStart(2, "0")
  const iso = (d: Date) =>
    `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`
  switch (range) {
    case "All":
      return undefined
    case "YTD":
      return `${today.getFullYear()}-01-01`
    default: {
      const months = { "1M": 1, "6M": 6, "1Y": 12 }[range]
      const start = new Date(today)
      start.setMonth(start.getMonth() - months)
      return iso(start)
    }
  }
}

export interface ChartRow {
  date: string
  value: number | null
  netInvested: number | null
}

/** Chart rows from `from` on. Null stays null: the chart breaks over a gap. */
export function chartRows(
  points: readonly ValuePoint[],
  from: string | undefined
): ChartRow[] {
  return points
    .filter((p) => !from || p.date >= from)
    .map((p) => ({
      date: p.date,
      value: p.value ? Number(p.value.amount) : null,
      netInvested: p.netInvested ? Number(p.netInvested.amount) : null,
    }))
}
