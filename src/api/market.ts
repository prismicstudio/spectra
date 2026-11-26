import { z } from "zod"

import { MoneySchema } from "@/api/money"
import { command } from "@/lib/ipc"

/** Mirrors `spectra_core::market::PriceQuote`. */
export const PriceQuoteSchema = z.object({
  close: MoneySchema,
  date: z.string(),
  source: z.string(),
  fetchedAt: z.string(),
  stale: z.boolean(),
})

/** Mirrors `spectra_core::market::Valuation` (trading currency). */
export const ValuationSchema = z.object({
  exchange: z.string(),
  ticker: z.string(),
  price: PriceQuoteSchema,
  marketValue: MoneySchema,
  unrealizedPl: MoneySchema.nullable(),
  unrealizedPlPct: z.string().nullable(),
  weight: z.string().nullable(),
})

export type Valuation = z.infer<typeof ValuationSchema>

/** Mirrors `spectra_core::market::RefreshReport`. */
export const RefreshReportSchema = z.object({
  skipped: z.boolean(),
  resolved: z.array(z.string()),
  unresolved: z.array(z.string()),
  pricesAdded: z.number().int(),
  failures: z.array(
    z.object({ subject: z.string(), source: z.string(), message: z.string() })
  ),
})

export type RefreshReport = z.infer<typeof RefreshReportSchema>

/**
 * Resolves Listings and fetches missing prices. Without `force` the core
 * skips it if an automatic refresh already ran today.
 */
export function refreshMarketData(force: boolean) {
  return command("refresh_market_data", RefreshReportSchema, { force })
}
