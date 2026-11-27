import { z } from "zod"

import { MoneySchema } from "@/api/money"
import { InstrumentRefSchema } from "@/api/transactions"
import { command } from "@/lib/ipc"

/** Mirrors `spectra_core::AllocationDimension`. */
export const AllocationDimensionSchema = z.enum([
  "holding",
  "currency",
  "assetType",
  "domicile",
  "sector",
])

export type AllocationDimension = z.infer<typeof AllocationDimensionSchema>

/** Mirrors `spectra_core::AllocationSlice`. */
export const AllocationSliceSchema = z.object({
  /** ISIN, currency, asset type, country code or sector; null for the
   * untagged / unknown bucket. */
  key: z.string().nullable(),
  label: z.string(),
  /** Market value in the Base Currency. */
  value: MoneySchema,
  /** Percent of the total, 2 decimals. */
  percent: z.string(),
})

export type AllocationSlice = z.infer<typeof AllocationSliceSchema>

/** Mirrors `spectra_core::Allocation`. */
export const AllocationSchema = z.object({
  dimension: AllocationDimensionSchema,
  baseCurrency: z.string(),
  total: MoneySchema.nullable(),
  /** Largest first. */
  slices: z.array(AllocationSliceSchema),
  /** Open Holdings without a price or reference rate, left out. */
  unvalued: z.array(InstrumentRefSchema),
})

export type Allocation = z.infer<typeof AllocationSchema>

/** The Portfolio's (or one Account's) market value split by `dimension`. */
export function allocation(dimension: AllocationDimension, account?: number) {
  return command("allocation", AllocationSchema, {
    query: { dimension, account: account ?? null },
  })
}
