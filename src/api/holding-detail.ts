import { z } from "zod"

import {
  BaseDividendAmountsSchema,
  DividendAmountsSchema,
} from "@/api/dividends"
import { HoldingSchema } from "@/api/holdings"
import { ListingSchema } from "@/api/market"
import { MoneySchema } from "@/api/money"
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

/** Mirrors `spectra_core::YieldOnCost` (Base Currency). */
export const YieldOnCostSchema = z.object({
  trailingGross: MoneySchema,
  percent: z.string(),
})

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
