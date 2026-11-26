import { useCallback, useEffect, useState } from "react"

import { deleteImport, listImports, type ImportSummary } from "@/api/imports"

/** All Imports; `undefined` while loading. */
export function useImports() {
  const [imports, setImports] = useState<ImportSummary[] | undefined>()
  const [loadError, setLoadError] = useState<Error | undefined>()

  const reload = useCallback(async () => {
    try {
      setImports(await listImports())
      setLoadError(undefined)
    } catch (error) {
      setLoadError(error as Error)
    }
  }, [])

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

  return {
    imports,
    loadError,
    reload,
    remove: async (id: ImportSummary["id"]) => {
      await deleteImport(id)
      await reload()
    },
  }
}
