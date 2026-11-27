import { z } from "zod"

/** Mirrors `spectra_core::Money`: an exact decimal string plus ISO currency. */
export const MoneySchema = z.object({
  amount: z.string(),
  currency: z.string(),
})

export type Money = z.infer<typeof MoneySchema>

/** Formats for display only; the decimal string is passed to Intl unrounded. */
export function formatMoney(money: Money) {
  try {
    return new Intl.NumberFormat(undefined, {
      style: "currency",
      currency: money.currency,
      maximumFractionDigits: 20,
    }).format(money.amount as Intl.StringNumericLiteral)
  } catch {
    return `${money.amount} ${money.currency}`
  }
}

/**
 * Text colour for a signed figure (P/L, return): the positive token above
 * zero, the negative token below,
 * none at zero or when unknown. Takes the decimal string of an amount or
 * percentage.
 */
export function signTone(value?: string | null) {
  if (value == null) return ""
  const n = Number(value)
  if (n > 0) return "text-positive"
  if (n < 0) return "text-negative"
  return ""
}

/**
 * A percentage (decimal string) for display with two decimals; `signed`
 * adds a "+" above zero. `undefined` when unknown.
 */
export function formatPercent(
  value?: string | null,
  { signed = false }: { signed?: boolean } = {}
) {
  if (value == null) return undefined
  const n = Number(value)
  const text = n.toLocaleString(undefined, {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  })
  return `${signed && n > 0 ? "+" : ""}${text}%`
}
