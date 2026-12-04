import { useSyncExternalStore } from "react"

import { refreshMarketData, type RefreshReport } from "@/api/market"
import {
  enqueue,
  runsOf,
  type QueuedRefresh,
  type RefreshRequest,
} from "@/lib/refresh-queue"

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

type Command = () => Promise<RefreshReport>

/** Requests made while a refresh runs; they run once it finished. */
let queued: QueuedRefresh<Command> | undefined
/** Resolve the promises of the queued requests. */
let waiting: (() => void)[] = []

/**
 * Refreshes market data; `force` for the manual button. A refresh requested
 * while one runs runs after it, coalesced with other such requests.
 */
export function refresh(force: boolean) {
  return request({ force })
}

/**
 * Runs a command that ends in a refresh (e.g. a Listing override), so views
 * reload once it finished. While a refresh runs, it runs after it.
 */
export function track(run: Command) {
  return request({ command: run })
}

function request(next: RefreshRequest<Command>): Promise<void> {
  queued = enqueue(queued, next)
  const done = new Promise<void>((resolve) => waiting.push(resolve))
  if (!state.refreshing) void drain()
  return done
}

/** Runs queued requests until none is left; refreshing until then. */
async function drain() {
  set({ refreshing: true })
  while (queued) {
    const runs = runsOf(queued)
    const finished = waiting
    queued = undefined
    waiting = []
    for (const run of runs) {
      await settle(
        "command" in run ? run.command : () => refreshMarketData(run.refresh)
      )
    }
    finished.forEach((resolve) => resolve())
  }
  set({ refreshing: false })
}

async function settle(run: Command) {
  try {
    const report = await run()
    set({
      report: report.skipped && !report.offline ? state.report : report,
      error: undefined,
      version: report.skipped ? state.version : state.version + 1,
    })
  } catch (error) {
    set({ error: error as Error })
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
