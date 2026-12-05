import { z } from "zod"

import {
  BaseDividendAmountsSchema,
  DividendAmountsSchema,
  localToday,
  YieldOnCostSchema,
} from "@/api/dividends"
import { HoldingSchema } from "@/api/holdings"
import { ListingSchema } from "@/api/market"
import { MoneySchema } from "@/api/money"
import { PeriodReturnSchema } from "@/api/portfolio"
import { TransactionSchema } from "@/api/transactions"
import { command } from "@/lib/ipc"

/** Mirrors `spectra_core::HoldingDividend`. */
export const HoldingDividendSchema = z.object({
  accountId: z.number().int(),
  date: z.string(),
  gross: MoneySchema,
  withholdingTax: MoneySchema,
  net: MoneySchema,
  settled: MoneySchema.nullable(),
  /** At the ECB rate of its date; null without a rate. */
  base: BaseDividendAmountsSchema.nullable(),
})

export type HoldingDividend = z.infer<typeof HoldingDividendSchema>

/** Mirrors `spectra_core::HoldingDetail`. */
export const HoldingDetailSchema = z.object({
  holding: HoldingSchema,
  transactions: z.array(TransactionSchema),
  dividends: z.array(HoldingDividendSchema),
  dividendTotals: z.array(DividendAmountsSchema),
  dividendTotalsBase: BaseDividendAmountsSchema.nullable(),
  yieldOnCost: YieldOnCostSchema.nullable(),
  listings: z.array(ListingSchema),
  sector: z.string().nullable(),
  /** Period Return over every range, in the Base Currency. */
  returns: z.array(PeriodReturnSchema),
})

export type HoldingDetail = z.infer<typeof HoldingDetailSchema>

/** One Holding of an Account, or of the Portfolio without `account`. */
export function holdingDetail(isin: string, account?: number) {
  return command("holding_detail", HoldingDetailSchema, {
    isin,
    account: account ?? null,
  })
}

/** Tags the Instrument with a sector; `null` or blank removes the tag. */
export function setSector(isin: string, sector: string | null) {
  return command("set_sector", z.null(), { isin, sector })
}

/** Sector tags in use, for suggestions. */
export function listSectors() {
  return command("list_sectors", z.array(z.string()))
}

/** Mirrors `spectra_core::market::PriceHistory`. */
export const PriceHistorySchema = z.object({
  exchange: z.string().nullable(),
  ticker: z.string().nullable(),
  currency: z.string().nullable(),
  /** Oldest first, split-adjusted as of today. */
  closes: z.array(z.object({ date: z.string(), close: z.string() })),
  /** Whether the history from before the Instrument was held is stored. */
  complete: z.boolean(),
})

export type PriceHistory = z.infer<typeof PriceHistorySchema>

/** The stored closes of the Instrument's chosen Listing. */
export function priceHistory(isin: string) {
  return command("price_history", PriceHistorySchema, {
    isin,
    today: localToday(),
  })
}

/** Mirrors `spectra_core::market::HistoryFetch`. */
export const HistoryFetchSchema = z.object({
  offline: z.boolean(),
  added: z.number().int(),
  failure: z.string().nullable(),
})

/**
 * Fetches the chosen Listing's history from before it was held (once) and
 * any days missing up to today.
 */
export function fetchPriceHistory(isin: string) {
  return command("fetch_price_history", HistoryFetchSchema, {
    isin,
    today: localToday(),
  })
}
