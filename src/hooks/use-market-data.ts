import { useSyncExternalStore } from "react"

import { refreshMarketData, type RefreshReport } from "@/api/market"

/** How often to offer the core an automatic refresh; it runs at most daily. */
const AUTO_REFRESH_INTERVAL_MS = 60 * 60 * 1000

interface MarketDataState {
  refreshing: boolean
  /** Bumped after every refresh that ran, so views reload their data. */
  version: number
  report?: RefreshReport
  error?: Error
}

let state: MarketDataState = { refreshing: false, version: 0 }
const listeners = new Set<() => void>()

function set(next: Partial<MarketDataState>) {
  state = { ...state, ...next }
  listeners.forEach((listener) => listener())
}

/** Refreshes market data; `force` for the manual button. */
export function refresh(force: boolean) {
  return track(() => refreshMarketData(force))
}

/**
 * Runs a command that ends in a refresh (e.g. a Listing override), so views
 * reload once it finished.
 */
export async function track(run: () => Promise<RefreshReport>) {
  if (state.refreshing) return
  set({ refreshing: true })
  try {
    const report = await run()
    set({
      refreshing: false,
      report: report.skipped && !report.offline ? state.report : report,
      error: undefined,
      version: report.skipped ? state.version : state.version + 1,
    })
  } catch (error) {
    set({ refreshing: false, error: error as Error })
  }
}

/**
 * Makes views reload without a refresh, e.g. after the Base Currency
 * changed (every amount is revalued).
 */
export function invalidate() {
  set({ version: state.version + 1 })
}

/** Refresh on launch, then offer one every hour (the core keeps it daily). */
export function startAutoRefresh() {
  void refresh(false)
  const timer = window.setInterval(
    () => void refresh(false),
    AUTO_REFRESH_INTERVAL_MS
  )
  return () => window.clearInterval(timer)
}

function subscribe(listener: () => void) {
  listeners.add(listener)
  return () => listeners.delete(listener)
}

export function useMarketData() {
  return useSyncExternalStore(subscribe, () => state)
}
