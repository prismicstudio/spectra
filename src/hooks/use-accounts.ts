import { useCallback, useEffect, useState } from "react"

import {
  createAccount,
  deleteAccount,
  listAccounts,
  renameAccount,
  type Account,
} from "@/api/accounts"

/** The Accounts list, reloaded after every change made through it. */
export function useAccounts() {
  const [accounts, setAccounts] = useState<Account[] | undefined>()
  const [loadError, setLoadError] = useState<Error | undefined>()

  const reload = useCallback(async () => {
    try {
      setAccounts(await listAccounts())
      setLoadError(undefined)
    } catch (error) {
      setLoadError(error as Error)
    }
  }, [])

  useEffect(() => {
    let cancelled = false
    listAccounts().then(
      (loaded) => !cancelled && setAccounts(loaded),
      (error: Error) => !cancelled && setLoadError(error)
    )
    return () => {
      cancelled = true
    }
  }, [])

  return {
    accounts,
    loadError,
    reload,
    create: async (name: string) => {
      await createAccount(name)
      await reload()
    },
    rename: async (id: Account["id"], name: string) => {
      await renameAccount(id, name)
      await reload()
    },
    remove: async (id: Account["id"]) => {
      await deleteAccount(id)
      await reload()
    },
  }
}
