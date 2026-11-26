import { useEffect, useState } from "react"

import { listImports, type ImportSummary } from "@/api/imports"

/** All Imports; `undefined` while loading. */
export function useImports() {
  const [imports, setImports] = useState<ImportSummary[] | undefined>()
  const [loadError, setLoadError] = useState<Error | undefined>()

  useEffect(() => {
    let cancelled = false
    listImports().then(
      (loaded) => !cancelled && setImports(loaded),
      (error: Error) => !cancelled && setLoadError(error)
    )
    return () => {
      cancelled = true
    }
  }, [])

  return { imports, loadError }
}
