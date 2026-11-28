import type { Account } from "@/api/accounts"
import type { ImportSummary } from "@/api/imports"

/**
 * Looks up each Account's Imports in `imports`, keeping their order (the
 * core lists the newest first). An Account without Imports gets none.
 */
export function importsByAccount(
  imports: readonly ImportSummary[]
): (accountId: Account["id"]) => ImportSummary[] {
  const grouped = new Map<Account["id"], ImportSummary[]>()
  for (const item of imports) {
    const list = grouped.get(item.accountId)
    if (list) list.push(item)
    else grouped.set(item.accountId, [item])
  }
  return (accountId) => grouped.get(accountId) ?? []
}
