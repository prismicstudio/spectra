import { z } from "zod"

import { MoneySchema } from "@/api/money"
import { InstrumentRefSchema } from "@/api/transactions"
import { command } from "@/lib/ipc"

/** Mirrors `spectra_core::DividendAmounts`: one original currency. */
export const DividendAmountsSchema = z.object({
  gross: MoneySchema,
  withholdingTax: MoneySchema,
  net: MoneySchema,
  settled: z.array(MoneySchema),
})

export type DividendAmounts = z.infer<typeof DividendAmountsSchema>

/** Mirrors `spectra_core::BaseDividendAmounts`: in the Base Currency. */
export const BaseDividendAmountsSchema = z.object({
  gross: MoneySchema,
  withholdingTax: MoneySchema,
  net: MoneySchema,
})

export type BaseDividendAmounts = z.infer<typeof BaseDividendAmountsSchema>

export const DividendPeriodSchema = z.object({
  period: z.string(),
  amounts: z.array(DividendAmountsSchema),
  /** Null while a Dividend in it has no FX rate yet. */
  base: BaseDividendAmountsSchema.nullable(),
})

export type DividendPeriod = z.infer<typeof DividendPeriodSchema>

/** Mirrors `spectra_core::YieldOnCost` (Base Currency). */
export const YieldOnCostSchema = z.object({
  trailingGross: MoneySchema,
  percent: z.string(),
})

export type YieldOnCost = z.infer<typeof YieldOnCostSchema>

export const InstrumentDividendsSchema = z.object({
  instrument: InstrumentRefSchema,
  dividends: z.number().int(),
  lastPaid: z.string(),
  amounts: z.array(DividendAmountsSchema),
  base: BaseDividendAmountsSchema.nullable(),
  /** Of the open Holding; null when not held or not computable. */
  yieldOnCost: YieldOnCostSchema.nullable(),
})

export type InstrumentDividends = z.infer<typeof InstrumentDividendsSchema>

/** Mirrors `spectra_core::DividendSummary`. */
export const DividendSummarySchema = z.object({
  baseCurrency: z.string(),
  thisYear: z.array(DividendAmountsSchema),
  thisYearBase: BaseDividendAmountsSchema.nullable(),
  lastYear: z.array(DividendAmountsSchema),
  lastYearBase: BaseDividendAmountsSchema.nullable(),
  allTime: z.array(DividendAmountsSchema),
  allTimeBase: BaseDividendAmountsSchema.nullable(),
  byMonth: z.array(DividendPeriodSchema),
  byYear: z.array(DividendPeriodSchema),
  byInstrument: z.array(InstrumentDividendsSchema),
})

export type DividendSummary = z.infer<typeof DividendSummarySchema>

export interface DividendQuery {
  account?: number
  /** ISO date that "this year" is relative to; defaults to today. */
  today?: string
}

/** Today's local date as `YYYY-MM-DD`. */
export function localToday() {
  const now = new Date()
  const pad = (n: number) => String(n).padStart(2, "0")
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`
}

export function dividendSummary(query: DividendQuery = {}) {
  return command("dividend_summary", DividendSummarySchema, {
    query: { ...query, today: query.today ?? localToday() },
  })
}
