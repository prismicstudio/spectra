import { z } from "zod"

import { localToday } from "@/api/dividends"
import { MoneySchema } from "@/api/money"
import { InstrumentRefSchema } from "@/api/transactions"
import { command } from "@/lib/ipc"

/** Mirrors `spectra_core::CashBalance`. */
export const CashBalanceSchema = z.object({
  balance: MoneySchema,
  /** At the latest rate; null without one. */
  base: MoneySchema.nullable(),
})

export type CashBalance = z.infer<typeof CashBalanceSchema>

/** Mirrors `spectra_core::TotalReturn`; each part null while unknown. */
export const TotalReturnSchema = z.object({
  unrealizedPl: MoneySchema.nullable(),
  realizedPl: MoneySchema.nullable(),
  netDividends: MoneySchema.nullable(),
  interest: MoneySchema.nullable(),
  /** Standalone Fees, as a positive cost. */
  fees: MoneySchema.nullable(),
  total: MoneySchema.nullable(),
  /** Of net invested capital, 2 decimals. */
  totalPct: z.string().nullable(),
})

export type TotalReturn = z.infer<typeof TotalReturnSchema>

/** Mirrors `spectra_core::PortfolioSummary`. */
export const PortfolioSummarySchema = z.object({
  baseCurrency: z.string(),
  value: MoneySchema.nullable(),
  holdingsValue: MoneySchema.nullable(),
  unpriced: z.array(InstrumentRefSchema),
  /** Holdings without a Base Currency cost: Realized P/L is unknown. */
  uncosted: z.array(InstrumentRefSchema),
  cash: z.array(CashBalanceSchema),
  cashValue: MoneySchema.nullable(),
  netInvested: MoneySchema.nullable(),
  netDividendsThisYear: MoneySchema.nullable(),
  totalReturn: TotalReturnSchema,
})

export type PortfolioSummary = z.infer<typeof PortfolioSummarySchema>

/** Mirrors `spectra_core::ValuePoint`. */
export const ValuePointSchema = z.object({
  date: z.string(),
  /** Null is a gap: something held had no price or rate yet. */
  value: MoneySchema.nullable(),
  netInvested: MoneySchema.nullable(),
})

export type ValuePoint = z.infer<typeof ValuePointSchema>

/** Mirrors `spectra_core::ValueHistory`. */
export const ValueHistorySchema = z.object({
  baseCurrency: z.string(),
  /** One per calendar day, oldest first. */
  points: z.array(ValuePointSchema),
})

export type ValueHistory = z.infer<typeof ValueHistorySchema>

function portfolioQuery(account?: number) {
  return { query: { account: account ?? null, today: localToday() } }
}

/** Value, cash, net invested capital and total return of the Portfolio. */
export function portfolioSummary(account?: number) {
  return command(
    "portfolio_summary",
    PortfolioSummarySchema,
    portfolioQuery(account)
  )
}

/** Daily Portfolio value and net invested capital since the first Transaction. */
export function valueHistory(account?: number) {
  return command("value_history", ValueHistorySchema, portfolioQuery(account))
}
