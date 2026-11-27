import { z } from "zod"

import { ValuationSchema } from "@/api/market"
import { MoneySchema } from "@/api/money"
import { InstrumentRefSchema } from "@/api/transactions"
import { command } from "@/lib/ipc"

/** Mirrors `spectra_core::HoldingCost`. */
export const HoldingCostSchema = z.object({
  averageCost: MoneySchema,
  costValue: MoneySchema,
  realizedPl: MoneySchema,
})

export type HoldingCost = z.infer<typeof HoldingCostSchema>

/** Mirrors `spectra_core::Holding`. */
export const HoldingSchema = z.object({
  accountId: z.number().int().nullable(),
  instrument: InstrumentRefSchema,
  quantity: z.string(),
  closed: z.boolean(),
  trading: HoldingCostSchema.nullable(),
  base: HoldingCostSchema.nullable(),
  /** An Unclassified row concerns this Instrument: the quantity may be wrong. */
  quantityWarning: z.boolean(),
  /** ISINs this Holding had before ISIN changes, oldest first. */
  previousIsins: z.array(z.string()),
  valuation: ValuationSchema.nullable(),
})

export type Holding = z.infer<typeof HoldingSchema>

/** Mirrors `spectra_core::HoldingQuery`. Without `account`: the Portfolio. */
export interface HoldingQuery {
  account?: number
  includeClosed?: boolean
}

export function listHoldings(query: HoldingQuery = {}) {
  return command("list_holdings", z.array(HoldingSchema), { query })
}
