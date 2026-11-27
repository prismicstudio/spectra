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

/** Mirrors `spectra_core::market::BaseValuation` (Base Currency). */
export const BaseValuationSchema = z.object({
  marketValue: MoneySchema,
  unrealizedPl: MoneySchema.nullable(),
  unrealizedPlPct: z.string().nullable(),
})

/**
 * Mirrors `spectra_core::market::Valuation`: trading currency, with the
 * Base Currency figures in `base` (null without an FX rate).
 */
export const ValuationSchema = z.object({
  exchange: z.string(),
  ticker: z.string(),
  price: PriceQuoteSchema,
  marketValue: MoneySchema,
  unrealizedPl: MoneySchema.nullable(),
  unrealizedPlPct: z.string().nullable(),
  weight: z.string().nullable(),
  base: BaseValuationSchema.nullable(),
})

export type Valuation = z.infer<typeof ValuationSchema>

/** Mirrors `spectra_core::market::RefreshReport`. */
export const RefreshReportSchema = z.object({
  skipped: z.boolean(),
  /** Skipped because Offline Mode is on. */
  offline: z.boolean(),
  resolved: z.array(z.string()),
  unresolved: z.array(z.string()),
  pricesAdded: z.number().int(),
  ratesAdded: z.number().int(),
  failures: z.array(
    z.object({ subject: z.string(), source: z.string(), message: z.string() })
  ),
  /** Providers that rejected their key; skipped until the key changes. */
  disabledSources: z.array(z.string()),
})

export type RefreshReport = z.infer<typeof RefreshReportSchema>

/**
 * Resolves Listings and fetches missing prices. Without `force` the core
 * skips it if an automatic refresh already ran today.
 */
export function refreshMarketData(force: boolean) {
  return command("refresh_market_data", RefreshReportSchema, { force })
}

/** Mirrors `spectra_core::market::Listing`: a candidate for pricing. */
export const ListingSchema = z.object({
  id: z.number().int(),
  isin: z.string(),
  /** OpenFIGI exchange code. */
  exchange: z.string(),
  ticker: z.string(),
  name: z.string().nullable(),
  currency: z.string().nullable(),
  assetType: z.string(),
  chosen: z.boolean(),
  overridden: z.boolean(),
})

export type Listing = z.infer<typeof ListingSchema>

/**
 * Prices the Instrument from `listing` (`null` returns to the automatic
 * choice), then refreshes so the new Listing's prices are fetched.
 */
export function setListingOverride(isin: string, listing: number | null) {
  return command("set_listing_override", RefreshReportSchema, {
    isin,
    listing,
  })
}

/** Mirrors `spectra_core::market::PriceProviderOrder`. */
export const PriceProviderOrderSchema = z.enum(["eodhdFirst", "yahooFirst"])

export type PriceProviderOrder = z.infer<typeof PriceProviderOrderSchema>

/** Mirrors `spectra_core::market::MarketSettings`; never carries the key. */
export const MarketSettingsSchema = z.object({
  hasEodhdKey: z.boolean(),
  priceOrder: PriceProviderOrderSchema,
})

export type MarketSettings = z.infer<typeof MarketSettingsSchema>

export function marketSettings() {
  return command("market_settings", MarketSettingsSchema)
}

/** Stores the user's own EODHD key locally, or clears it with `null`. */
export function setEodhdKey(key: string | null) {
  return command("set_eodhd_key", z.null(), { key })
}

export function setPriceProviderOrder(order: PriceProviderOrder) {
  return command("set_price_provider_order", z.null(), { order })
}
