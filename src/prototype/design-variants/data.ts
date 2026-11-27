/** PROTOTYPE (throwaway): Dashboard data shared by every variant. */
import { useEffect, useMemo, useState } from "react"

import {
  allocation as loadAllocation,
  type Allocation,
  type AllocationDimension,
} from "@/api/allocation"
import { listHoldings } from "@/api/holdings"
import { portfolioSummary, valueHistory } from "@/api/portfolio"
import { useMarketBound } from "@/hooks/use-market-bound"
import { useMarketData } from "@/hooks/use-market-data"

const loadSummary = () => portfolioSummary()
const loadHistory = () => valueHistory()
const loadHoldings = () => listHoldings()

export const useSummary = () => useMarketBound(loadSummary)
export const useHoldings = () => useMarketBound(loadHoldings)

export const DIMENSIONS: { value: AllocationDimension; label: string }[] = [
  { value: "holding", label: "Holding" },
  { value: "currency", label: "Currency" },
  { value: "assetType", label: "Asset type" },
  { value: "domicile", label: "Domicile" },
  { value: "sector", label: "Sector" },
]

export function useAllocation(dimension: AllocationDimension) {
  const [loaded, setLoaded] = useState<Allocation>()
  const { version } = useMarketData()
  useEffect(() => {
    let cancelled = false
    loadAllocation(dimension).then((a) => !cancelled && setLoaded(a))
    return () => {
      cancelled = true
    }
  }, [dimension, version])
  return loaded?.dimension === dimension ? loaded : undefined
}

export const RANGES = ["1M", "6M", "YTD", "1Y", "All"] as const
export type Range = (typeof RANGES)[number]

function rangeStart(range: Range, today: Date) {
  const pad = (n: number) => String(n).padStart(2, "0")
  if (range === "All") return undefined
  if (range === "YTD") return `${today.getFullYear()}-01-01`
  const start = new Date(today)
  start.setMonth(start.getMonth() - { "1M": 1, "6M": 6, "1Y": 12 }[range])
  return `${start.getFullYear()}-${pad(start.getMonth() + 1)}-${pad(start.getDate())}`
}

export function useHistory(range: Range) {
  const { data } = useMarketBound(loadHistory)
  const rows = useMemo(() => {
    if (!data) return undefined
    const from = rangeStart(range, new Date())
    return data.points
      .filter((p) => !from || p.date >= from)
      .map((p) => ({
        date: p.date,
        value: p.value ? Number(p.value.amount) : null,
        netInvested: p.netInvested ? Number(p.netInvested.amount) : null,
      }))
  }, [data, range])
  return { rows, baseCurrency: data?.baseCurrency ?? "EUR" }
}

/** Whole or 2-decimal currency, for big figures and axes. */
export function money(
  amount: number | string | undefined | null,
  currency = "EUR",
  digits = 2
) {
  if (amount == null) return "Unknown"
  return new Intl.NumberFormat(undefined, {
    style: "currency",
    currency,
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
  }).format(Number(amount))
}

export function signedMoney(
  amount: string | number | undefined | null,
  currency = "EUR"
) {
  if (amount == null) return "Unknown"
  const n = Number(amount)
  return `${n > 0 ? "+" : n < 0 ? "−" : ""}${money(Math.abs(n), currency)}`
}

export function pct(value: string | number | null | undefined, signed = false) {
  if (value == null) return "–"
  const n = Number(value)
  const text = Math.abs(n).toLocaleString(undefined, {
    minimumFractionDigits: n !== 0 && Math.abs(n) < 10 ? 1 : 0,
    maximumFractionDigits: 1,
  })
  return `${signed ? (n > 0 ? "+" : n < 0 ? "−" : "") : n < 0 ? "−" : ""}${text}%`
}

export function tone(value: string | number | null | undefined) {
  if (value == null) return ""
  const n = Number(value)
  return n > 0 ? "text-(--positive)" : n < 0 ? "text-(--negative)" : ""
}

const short = new Intl.DateTimeFormat(undefined, {
  day: "numeric",
  month: "short",
})
const withYear = new Intl.DateTimeFormat(undefined, {
  day: "numeric",
  month: "short",
  year: "numeric",
})

export function formatDate(iso: string, year = false) {
  const [y, m, d] = iso.split("-").map(Number)
  return (year ? withYear : short).format(new Date(y, m - 1, d))
}

const regionNames = (() => {
  try {
    return new Intl.DisplayNames(undefined, { type: "region" })
  } catch {
    return undefined
  }
})()

export function sliceLabel(
  dimension: AllocationDimension,
  key: string | null,
  label: string
) {
  if (dimension !== "domicile" || !key) return label
  try {
    return regionNames?.of(key) ?? key
  } catch {
    return key
  }
}
