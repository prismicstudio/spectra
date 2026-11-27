import { z } from "zod"

import type { Account } from "@/api/accounts"
import { TransactionTypeSchema, type TransactionType } from "@/api/transactions"
import { command } from "@/lib/ipc"

/** Mirrors `spectra_core::RawRow`: a stored broker row, verbatim. */
export const RawRowSchema = z.object({
  id: z.number().int(),
  importId: z.number().int(),
  accountId: z.number().int(),
  fileName: z.string(),
  rowNumber: z.number().int(),
  cells: z.array(z.string()),
  columns: z.array(z.string()),
  fingerprint: z.string(),
  overrideType: TransactionTypeSchema.nullable(),
})

export type RawRow = z.infer<typeof RawRowSchema>

/** The Raw Rows with the given ids, e.g. a Transaction's. */
export function rawRows(ids: number[]) {
  return command("raw_rows", z.array(RawRowSchema), { ids })
}

/** Raw Rows of Unclassified Transactions, of one Account or all. */
export function reviewList(accountId?: Account["id"]) {
  return command("review_list", z.array(RawRowSchema), {
    accountId: accountId ?? null,
  })
}

/**
 * Sets the Override of the Account's rows with these Fingerprints and
 * re-derives its Transactions. Works before the rows are committed too.
 */
export function setOverride(
  accountId: Account["id"],
  fingerprints: string[],
  transactionType: Exclude<TransactionType, "unclassified">
) {
  return command("set_override", z.null(), {
    accountId,
    fingerprints,
    transactionType,
  })
}

export function clearOverride(
  accountId: Account["id"],
  fingerprints: string[]
) {
  return command("clear_override", z.null(), { accountId, fingerprints })
}
