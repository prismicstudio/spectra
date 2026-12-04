import { useEffect, useState } from "react"

import { useMarketData } from "@/hooks/use-market-data"
import { awaitingMarketData } from "@/lib/market-pending"

/**
 * Loads a view model and reloads it after every market-data refresh (and
 * Base Currency change). `load` should be a stable function.
 *
 * `pending` says the loaded data may still change: a refresh is in flight
 * or its result is being reloaded. Figures missing meanwhile (e.g. a new
 * Instrument's first price) should show as loading, not as Unknown.
 */
export function useMarketBound<T>(load: () => Promise<T>) {
  const [data, setData] = useState<T>()
  const [loadedVersion, setLoadedVersion] = useState(0)
  const [error, setError] = useState<Error>()
  const market = useMarketData()
  const { version } = market

  useEffect(() => {
    let cancelled = false
    load().then(
      (result) => {
        if (cancelled) return
        setData(result)
        setLoadedVersion(version)
        setError(undefined)
      },
      (failure: Error) => !cancelled && setError(failure)
    )
    return () => {
      cancelled = true
    }
  }, [load, version])

  return {
    data,
    error,
    pending: data !== undefined && awaitingMarketData(market, loadedVersion),
  }
}
