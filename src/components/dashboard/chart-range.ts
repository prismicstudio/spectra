import type { ValuePoint } from "@/api/portfolio"

export interface ChartRow {
  date: string
  value: number | null
  /**
   * The known value on days whose full value is unknown (some Holding had
   * no price or rate), and on the known days on either side of such a run
   * so its line joins the value's; null elsewhere.
   */
  partial: number | null
  netInvested: number | null
}

/** Chart rows from `from` on. Null stays null: the chart breaks over a gap. */
export function chartRows(
  points: readonly ValuePoint[],
  from: string | undefined
): ChartRow[] {
  const kept = points.filter((p) => !from || p.date >= from)
  const amount = (m: ValuePoint["value"]) => (m ? Number(m.amount) : null)
  const gap = (i: number) => i >= 0 && i < kept.length && !kept[i].value
  return kept.map((p, i) => ({
    date: p.date,
    value: amount(p.value),
    partial:
      gap(i) || gap(i - 1) || gap(i + 1)
        ? amount(p.value ?? p.knownValue)
        : null,
    netInvested: amount(p.netInvested),
  }))
}
