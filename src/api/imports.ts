import { z } from "zod"

import type { Account } from "@/api/accounts"
import { MoneySchema } from "@/api/money"
import { InstrumentRefSchema, TransactionTypeSchema } from "@/api/transactions"
import { command, type MismatchedBrokers } from "@/lib/ipc"

export const ImportReportSchema = z.object({
  importId: z.number().int().nullable(),
  broker: z.string(),
  exportKind: z.string(),
  fileName: z.string(),
  /** Display names of `cells` in `unclassified[].rows`. */
  columns: z.array(z.string()),
  totalRows: z.number().int(),
  newRows: z.number().int(),
  duplicateRows: z.number().int(),
  firstDate: z.string().nullable(),
  lastDate: z.string().nullable(),
  rowsByType: z.array(
    z.object({ transactionType: TransactionTypeSchema, rows: z.number().int() })
  ),
  unclassified: z.array(
    z.object({
      date: z.string(),
      instrument: InstrumentRefSchema.nullable(),
      amount: MoneySchema.nullable(),
      description: z.string(),
      rows: z.array(
        z.object({
          fingerprint: z.string(),
          cells: z.array(z.string()),
          overrideType: TransactionTypeSchema.nullable(),
        })
      ),
    })
  ),
  warnings: z.array(z.string()),
})

export type ImportReport = z.infer<typeof ImportReportSchema>

export const ImportSummarySchema = z.object({
  id: z.number().int(),
  accountId: z.number().int(),
  broker: z.string(),
  exportKind: z.string(),
  fileName: z.string(),
  importedAt: z.string(),
  newRows: z.number().int(),
})

export type ImportSummary = z.infer<typeof ImportSummarySchema>

/** Why an export from another Broker cannot go into the Account `accountName`. */
export function brokerMismatchMessage(
  accountName: string,
  brokers: MismatchedBrokers
): string {
  return `This is a ${brokers.file} export, but ${accountName} is a ${brokers.account} Account. Choose a ${brokers.file} Account, or a file exported from ${brokers.account}.`
}

/** What importing the file at `path` would do. Writes nothing. */
export function previewImport(accountId: Account["id"], path: string) {
  return command("preview_import", ImportReportSchema, { accountId, path })
}

export function commitImport(accountId: Account["id"], path: string) {
  return command("commit_import", ImportReportSchema, { accountId, path })
}

/** Drops the Overrides assigned during a preview that is not committed. */
export function cancelImportPreview(accountId: Account["id"]) {
  return command("cancel_import_preview", z.null(), { accountId })
}

export function listImports() {
  return command("list_imports", z.array(ImportSummarySchema))
}

/** Deletes the Import with its Raw Rows; its Account is re-derived. */
export function deleteImport(id: ImportSummary["id"]) {
  return command("delete_import", z.null(), { id })
}
