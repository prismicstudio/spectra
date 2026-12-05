import type { ValuePoint } from "@/api/portfolio"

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
