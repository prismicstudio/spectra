import { z } from "zod"

import { formatMoney, MoneySchema } from "@/api/money"
import { command } from "@/lib/ipc"

/** Mirrors `spectra_core::TransactionType`. */
export const TransactionTypeSchema = z.enum([
  "buy",
  "sell",
  "dividend",
  "dividendTax",
  "fee",
  "deposit",
  "withdrawal",
  "interest",
  "fxConversion",
  "corporateAction",
  "internal",
  "unclassified",
])

export type TransactionType = z.infer<typeof TransactionTypeSchema>

export const transactionTypeLabels: Record<TransactionType, string> = {
  buy: "Buy",
  sell: "Sell",
  dividend: "Dividend",
  dividendTax: "Dividend Tax",
  fee: "Fee",
  deposit: "Deposit",
  withdrawal: "Withdrawal",
  interest: "Interest",
  fxConversion: "FX Conversion",
  corporateAction: "Corporate Action",
  internal: "Internal",
  unclassified: "Unclassified",
}

/**
 * The colour of each Transaction Type, as a theme token (light and dark values
 * live in `index.css`). Related types share a hue family. Render a type through
 * `TransactionTypeChip`, not these values directly.
 */
export const transactionTypeColors: Record<TransactionType, string> = {
  buy: "var(--tx-buy)",
  sell: "var(--tx-sell)",
  dividend: "var(--tx-dividend)",
  dividendTax: "var(--tx-dividend-tax)",
  fee: "var(--tx-fee)",
  deposit: "var(--tx-deposit)",
  withdrawal: "var(--tx-withdrawal)",
  interest: "var(--tx-interest)",
  fxConversion: "var(--tx-fx-conversion)",
  corporateAction: "var(--tx-corporate-action)",
  internal: "var(--tx-internal)",
  unclassified: "var(--tx-unclassified)",
}

export const InstrumentRefSchema = z.object({
  isin: z.string(),
  name: z.string(),
})

export const TransactionSchema = z.object({
  id: z.number().int(),
  accountId: z.number().int(),
  date: z.string(),
  transactionType: TransactionTypeSchema,
  instrument: InstrumentRefSchema.nullable(),
  amount: MoneySchema.nullable(),
  description: z.string(),
  details: z.object({ kind: z.string() }).loose(),
  rawRowIds: z.array(z.number().int()),
})

export type Transaction = z.infer<typeof TransactionSchema>

/** Mirrors `spectra_core::TransactionQuery`; omitted fields do not filter. */
export interface TransactionQuery {
  account?: number
  /** ISO date, inclusive. */
  from?: string
  /** ISO date, inclusive. */
  to?: string
  /** Empty or omitted means every type except Internal. */
  types?: TransactionType[]
  isin?: string
}

export function listTransactions(query: TransactionQuery = {}) {
  return command("list_transactions", z.array(TransactionSchema), { query })
}

const FxConversionDetailsSchema = z.object({
  kind: z.literal("fxConversion"),
  sold: MoneySchema,
  bought: MoneySchema,
})

/**
 * The Transaction's cash effect for display: its amount, or for an FX
 * Conversion (two currencies, no single amount) what was sold and bought.
 */
export function amountLabel(transaction: Transaction) {
  if (transaction.amount) return formatMoney(transaction.amount)
  const fx = FxConversionDetailsSchema.safeParse(transaction.details)
  if (fx.success) {
    return `${formatMoney(fx.data.sold)} → ${formatMoney(fx.data.bought)}`
  }
  return ""
}
