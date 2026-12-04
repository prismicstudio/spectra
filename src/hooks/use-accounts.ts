import { useEffect, useSyncExternalStore } from "react"

import {
  deleteAccount,
  listAccounts,
  renameAccount,
  type Account,
} from "@/api/accounts"

interface AccountsState {
  /** `undefined` until first loaded. */
  accounts?: Account[]
  loadError?: Error
}

/**
 * The Account list, shared app-wide: every view (and the onboarding gate)
 * sees the same list, so a change made anywhere (an Import into a new
 * Account, deleting the last Account, a restore) reaches all of them.
 */
let state: AccountsState = {}
const listeners = new Set<() => void>()
/** Bumped per load so only the latest load's result lands. */
let generation = 0

function set(next: AccountsState) {
  state = next
  listeners.forEach((listener) => listener())
}

/**
 * Reloads the Account list from the core, e.g. after a restore; resolves to
 * the list, or `undefined` when it could not be loaded.
 */
export async function reloadAccounts(): Promise<Account[] | undefined> {
  const current = ++generation
  try {
    const accounts = await listAccounts()
    if (current === generation) set({ accounts })
    return accounts
  } catch (error) {
    if (current === generation) set({ ...state, loadError: error as Error })
    return undefined
  }
}

function subscribe(listener: () => void) {
  listeners.add(listener)
  return () => listeners.delete(listener)
}

/** The Account list, reloaded on mount and after every change made through it. */
export function useAccounts() {
  const { accounts, loadError } = useSyncExternalStore(subscribe, () => state)

  useEffect(() => {
    void reloadAccounts()
  }, [])

  return {
    accounts,
    loadError,
    reload: async () => {
      await reloadAccounts()
    },
    rename: async (id: Account["id"], name: string) => {
      await renameAccount(id, name)
      await reloadAccounts()
    },
    remove: async (id: Account["id"]) => {
      await deleteAccount(id)
      await reloadAccounts()
    },
  }
}
