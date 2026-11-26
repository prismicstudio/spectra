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
