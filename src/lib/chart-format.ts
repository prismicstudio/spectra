/** A local ISO date (`2026-12-04`) as a Date, without a time zone shift. */
export function parseIso(iso: string) {
  const [y, m, d] = iso.split("-").map(Number)
  return new Date(y, m - 1, d)
}

export const shortDate = new Intl.DateTimeFormat(undefined, {
  day: "numeric",
  month: "short",
  year: "2-digit",
})

export const longDate = new Intl.DateTimeFormat(undefined, {
  dateStyle: "medium",
})

/** Amounts in `currency` with a fixed number of decimals. */
export function currencyFormat(currency: string, fractionDigits: number) {
  try {
    return new Intl.NumberFormat(undefined, {
      style: "currency",
      currency,
      minimumFractionDigits: fractionDigits,
      maximumFractionDigits: fractionDigits,
    })
  } catch {
    return new Intl.NumberFormat(undefined, {
      maximumFractionDigits: fractionDigits,
    })
  }
}
