import type { ValuePoint } from "@/api/portfolio"

export interface ChartRow {
  date: string
  /** The exact value; null on days without one. */
  value: number | null
  /**
   * On days without an exact value, the best known one: the value with
   * trade prices for Holdings without market data, else the known value
   * (leaving unpriced Holdings out). Also on the exact days on either side
   * of such a run, so its line joins the value's; null elsewhere.
   */
  estimate: number | null
  netInvested: number | null
}

/** Chart rows from `from` on. Null stays null: the chart breaks over a gap. */
export function chartRows(
  points: readonly ValuePoint[],
  from: string | undefined
): ChartRow[] {
  const kept = points.filter((p) => !from || p.date >= from)
  const amount = (m: ValuePoint["value"]) => (m ? Number(m.amount) : null)
  const inexact = (i: number) =>
    i >= 0 && i < kept.length && (!kept[i].value || kept[i].estimated)
  return kept.map((p, i) => ({
    date: p.date,
    value: inexact(i) ? null : amount(p.value),
    estimate:
      inexact(i) || inexact(i - 1) || inexact(i + 1)
        ? amount(p.value ?? p.knownValue)
        : null,
    netInvested: amount(p.netInvested),
  }))
}
