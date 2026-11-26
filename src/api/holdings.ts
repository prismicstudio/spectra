import { z } from "zod"

import { MoneySchema } from "@/api/money"
import { InstrumentRefSchema } from "@/api/transactions"
import { command } from "@/lib/ipc"

/** Mirrors `spectra_core::CostBasis`. */
export const CostBasisSchema = z.object({
  averageCost: MoneySchema,
  costValue: MoneySchema,
  realizedPl: MoneySchema,
})

export type CostBasis = z.infer<typeof CostBasisSchema>

/** Mirrors `spectra_core::Holding`. */
export const HoldingSchema = z.object({
  accountId: z.number().int().nullable(),
  instrument: InstrumentRefSchema,
  quantity: z.string(),
  closed: z.boolean(),
  trading: CostBasisSchema.nullable(),
  base: CostBasisSchema.nullable(),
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
