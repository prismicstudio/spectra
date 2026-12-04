import type { Account } from "@/api/accounts"
import type { ImportTarget } from "@/api/imports"

/** The "New Account…" choice of the import flow's target picker. */
export const NEW_ACCOUNT = "new"

/** What the user picked as the import target: an Account's id, or a new Account. */
export type TargetChoice = Account["id"] | typeof NEW_ACCOUNT

/**
 * The target the import flow opens with: the Account `requested` names (an
 * id, e.g. from the URL) when it exists, else "New Account…".
 */
export function initialTargetChoice(
  accounts: Account[],
  requested: string | null | undefined
): TargetChoice {
  const id = Number(requested)
  if (requested && Number.isInteger(id)) {
    const account = accounts.find((a) => a.id === id)
    if (account) return account.id
  }
  return NEW_ACCOUNT
}

/**
 * The import flow's location, with `accountId` preselected; without it the
 * flow opens on "New Account…". Read back by `initialTargetChoice`.
 */
export function importFlowHref(accountId?: Account["id"]): string {
  return accountId === undefined ? "/import" : `/import?account=${accountId}`
}

/**
 * The core's import target for `choice`; `name` names a new Account (a
 * preview needs none).
 */
export function importTarget(
  choice: TargetChoice,
  name?: string
): ImportTarget {
  if (choice !== NEW_ACCOUNT) return { kind: "existing", accountId: choice }
  return name === undefined ? { kind: "new" } : { kind: "new", name }
}

/**
 * Whether Overrides can be set in the preview. They are stored per Account,
 * so a new Account's Unclassified rows are reviewed after the Import.
 */
export function overridesAllowed(
  choice: TargetChoice
): choice is Account["id"] {
  return choice !== NEW_ACCOUNT
}
