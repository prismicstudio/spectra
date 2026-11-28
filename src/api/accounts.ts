import { z } from "zod"

import { command } from "@/lib/ipc"

export const AccountSchema = z.object({
  id: z.number().int(),
  name: z.string(),
  /** Display name of the Broker, set by the first Import; null before it. */
  broker: z.string().nullable(),
})

export type Account = z.infer<typeof AccountSchema>

/** The Account's Broker, or that it has none yet. */
export function accountBrokerLabel(account: Account): string {
  return account.broker ?? "No Imports yet"
}

export function listAccounts() {
  return command("list_accounts", z.array(AccountSchema))
}

/**
 * Checks, without writing, that a new Account could be named `name`; rejects
 * with the reason it cannot.
 */
export function checkAccountName(name: string) {
  return command("check_account_name", z.null(), { name })
}

export function renameAccount(id: Account["id"], name: string) {
  return command("rename_account", AccountSchema, { id, name })
}

/** Deletes the Account with its Imports and Transactions. */
export function deleteAccount(id: Account["id"]) {
  return command("delete_account", z.null(), { id })
}
