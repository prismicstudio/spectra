import { useEffect, useState } from "react"

import { useMarketData } from "@/hooks/use-market-data"

/**
 * Loads a view model and reloads it after every market-data refresh (and
 * Base Currency change). `load` should be a stable function.
 */
export function useMarketBound<T>(load: () => Promise<T>) {
  const [data, setData] = useState<T>()
  const [error, setError] = useState<Error>()
  const { version } = useMarketData()

  useEffect(() => {
    let cancelled = false
    load().then(
      (result) => {
        if (cancelled) return
        setData(result)
        setError(undefined)
      },
      (failure: Error) => !cancelled && setError(failure)
    )
    return () => {
      cancelled = true
    }
  }, [load, version])

  return { data, error }
}
