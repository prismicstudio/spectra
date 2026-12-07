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
  /** Null while a Holding is unpriced or a rate is missing. */
  value: MoneySchema.nullable(),
  /** Priced Holdings + cash: shown, marked partial, while `value` is null. */
  knownValue: MoneySchema.nullable(),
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
  /** The value leaving out what has no price or rate that day; display only. */
  knownValue: MoneySchema.nullable(),
  /** `value` counts some Holding at its trade price (no market data). */
  estimated: z.boolean(),
  netInvested: MoneySchema.nullable(),
})

export type ValuePoint = z.infer<typeof ValuePointSchema>

/** Mirrors `spectra_core::EstimateReason`. */
export const EstimateReasonSchema = z.enum(["noPrice", "noRate", "tradePrice"])

export type EstimateReason = z.infer<typeof EstimateReasonSchema>

/** Mirrors `spectra_core::EstimatedSpan`. */
export const EstimatedSpanSchema = z.object({
  instrument: InstrumentRefSchema,
  /** The Holding it belongs to now (differs after an ISIN change). */
  holdingIsin: z.string(),
  reason: EstimateReasonSchema,
  /** First and last such day. */
  from: z.string(),
  to: z.string(),
  days: z.number(),
})

export type EstimatedSpan = z.infer<typeof EstimatedSpanSchema>

/** Mirrors `spectra_core::ValueHistory`. */
export const ValueHistorySchema = z.object({
  baseCurrency: z.string(),
  /** One per calendar day, oldest first. */
  points: z.array(ValuePointSchema),
  /** Holdings that left days without an exact value. */
  estimated: z.array(EstimatedSpanSchema),
})

export type ValueHistory = z.infer<typeof ValueHistorySchema>

/** Mirrors `spectra_core::PeriodRange`, in the selector's order. */
export const PERIOD_RANGES = [
  "1D",
  "1W",
  "1M",
  "3M",
  "6M",
  "YTD",
  "1Y",
  "3Y",
  "5Y",
  "All",
] as const

export const PeriodRangeSchema = z.enum(PERIOD_RANGES)

export type PeriodRange = z.infer<typeof PeriodRangeSchema>

/** Mirrors `spectra_core::PeriodReturn`. */
export const PeriodReturnSchema = z.object({
  range: PeriodRangeSchema,
  /** The day before the range's first day. */
  from: z.string(),
  /** Today, or for 1D the day of the latest move. */
  to: z.string(),
  /** Longer than the history: measured from its start, as over All. */
  clamped: z.boolean(),
  /** Change in value minus capital added; null while unknown. */
  gain: MoneySchema.nullable(),
  /** Time-Weighted Return in percent; null while unknown. */
  twrPct: z.string().nullable(),
  /** Some day in the range had no exact value. */
  estimated: z.boolean(),
})

export type PeriodReturn = z.infer<typeof PeriodReturnSchema>

/** Mirrors `spectra_core::PeriodReturns`. */
export const PeriodReturnsSchema = z.object({
  baseCurrency: z.string(),
  returns: z.array(PeriodReturnSchema),
})

export type PeriodReturns = z.infer<typeof PeriodReturnsSchema>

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

/** The Portfolio's Period Return over every range. */
export function portfolioReturns(account?: number) {
  return command(
    "portfolio_returns",
    PeriodReturnsSchema,
    portfolioQuery(account)
  )
}
