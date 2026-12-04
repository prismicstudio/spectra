import { useState, type FormEvent } from "react"
import {
  CheckCircle2Icon,
  CheckIcon,
  FileTextIcon,
  FileUpIcon,
  PencilIcon,
  PlusIcon,
  Trash2Icon,
  WalletCardsIcon,
  XIcon,
} from "lucide-react"
import { Link, useLocation } from "react-router"
import { cn } from "cn"

import { accountBrokerLabel, type Account } from "@/api/accounts"
import type { ImportReport, ImportSummary } from "@/api/imports"
import { EmptyState } from "@/components/empty-state"
import { ErrorMessage } from "@/components/status-message"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { useAccounts } from "@/hooks/use-accounts"
import { useImports } from "@/hooks/use-imports"
import { importsByAccount } from "@/lib/account-imports"
import { confirmDestructive } from "@/lib/confirm"
import { importFlowHref } from "@/lib/import-target"

/** The Accounts screen's header action: the import flow into a new Account. */
export function AddAccountButton() {
  return (
    <Button
      size="sm"
      nativeButton={false}
      render={<Link to={importFlowHref()} />}
    >
      <PlusIcon />
      Add Account
    </Button>
  )
}

/** What the import flow hands the Accounts screen after a commit. */
export interface AccountsLocationState {
  imported?: ImportReport
}

/**
 * Every Account as a card with its Broker and its Imports, and the ways to
 * import into one, add one, rename or delete one, or delete an Import.
 */
export function AccountsScreen() {
  const accounts = useAccounts()
  const imports = useImports()
  const imported = (useLocation().state as AccountsLocationState | null)
    ?.imported

  const loadError = accounts.loadError ?? imports.loadError
  const importsOf = importsByAccount(imports.imports ?? [])
  const importedInto = accounts.accounts?.find(
    (a) => a.id === imported?.accountId
  )

  return (
    <div className="flex flex-col pb-4">
      <section className="px-sheet pt-8 pb-6">
        <div>
          <h2 className="text-[17px] font-semibold tracking-tight">
            Your broker accounts
          </h2>
          <p className="mt-1.5 max-w-xl text-[13.5px] leading-relaxed text-pretty text-muted-foreground">
            One Account per broker account. Every Import lands in an Account,
            and all Accounts together make up your Portfolio.
          </p>
        </div>
      </section>

      {imported && importedInto ? (
        <p
          role="status"
          className="mx-sheet mb-4 flex flex-wrap items-center gap-x-2 gap-y-1 rounded-lg border bg-muted/40 px-3 py-2 text-[13px]"
        >
          <CheckCircle2Icon aria-hidden className="size-4 text-positive" />
          <span>
            Imported {imported.newRows} new rows from {imported.fileName} into{" "}
            {importedInto.name}.
          </span>
          {imported.unclassified.length > 0 ? (
            <span className="text-muted-foreground">
              Some rows are Unclassified; assign their types under Transactions.
            </span>
          ) : null}
          <Link
            to="/transactions"
            className="font-medium text-primary underline-offset-4 hover:underline"
          >
            View Transactions
          </Link>
        </p>
      ) : null}

      {loadError ? (
        <ErrorMessage detail={loadError.message} className="px-sheet">
          Could not load Accounts.
        </ErrorMessage>
      ) : accounts.accounts === undefined ||
        imports.imports === undefined ? null : accounts.accounts.length ===
        0 ? (
        <EmptyState
          icon={WalletCardsIcon}
          title="No Accounts yet"
          description="Add an Account by importing its first broker export."
        />
      ) : (
        <ul className="grid gap-4 px-sheet">
          {accounts.accounts.map((account) => (
            <li key={account.id}>
              <AccountCard
                account={account}
                imports={importsOf(account.id)}
                highlightImport={imported?.importId ?? undefined}
                onRename={accounts.rename}
                onDelete={async (id) => {
                  await accounts.remove(id)
                  await imports.reload()
                }}
                onDeleteImport={async (id) => {
                  await imports.remove(id)
                  // The Account may have lost its last Import's rows.
                  await accounts.reload()
                }}
              />
            </li>
          ))}
        </ul>
      )}
    </div>
  )
}

function AccountCard({
  account,
  imports,
  highlightImport,
  onRename,
  onDelete,
  onDeleteImport,
}: {
  account: Account
  imports: ImportSummary[]
  highlightImport?: ImportSummary["id"]
  onRename: (id: Account["id"], name: string) => Promise<void>
  onDelete: (id: Account["id"]) => Promise<void>
  onDeleteImport: (id: ImportSummary["id"]) => Promise<void>
}) {
  const [editing, setEditing] = useState(false)
  const [error, setError] = useState<string>()

  async function attempt(action: () => Promise<void>) {
    try {
      await action()
      setError(undefined)
    } catch (caught) {
      setError((caught as Error).message)
    }
  }

  async function handleDelete() {
    const confirmed = await confirmDestructive(
      `Delete ${account.name}?`,
      `This deletes the Account "${account.name}" with all its Imports and Transactions. This cannot be undone.`,
      "Delete Account"
    )
    if (confirmed) await attempt(() => onDelete(account.id))
  }

  async function handleDeleteImport(item: ImportSummary) {
    const confirmed = await confirmDestructive(
      `Delete ${item.fileName}?`,
      `This deletes the Import of "${item.fileName}" into ${account.name} with its ${item.newRows} rows, and rebuilds that Account's Transactions without them. This cannot be undone.`,
      "Delete Import"
    )
    if (confirmed) await attempt(() => onDeleteImport(item.id))
  }

  return (
    <section
      aria-label={account.name}
      className="rounded-xl border bg-card text-card-foreground shadow-xs"
    >
      <header className="flex min-h-14 flex-wrap items-center gap-2 px-4 py-2.5">
        {editing ? (
          <RenameForm
            initialName={account.name}
            onSubmit={async (name) => {
              await onRename(account.id, name)
              setEditing(false)
            }}
            onCancel={() => setEditing(false)}
          />
        ) : (
          <>
            <span className="flex min-w-0 flex-1 items-center gap-2">
              <h3 className="truncate text-sm font-medium">{account.name}</h3>
              {account.broker ? (
                <Badge variant="secondary">{accountBrokerLabel(account)}</Badge>
              ) : (
                <span className="text-xs text-muted-foreground">
                  {accountBrokerLabel(account)}
                </span>
              )}
            </span>
            <Button
              variant="outline"
              size="sm"
              nativeButton={false}
              render={<Link to={importFlowHref(account.id)} />}
              aria-label={`Import into ${account.name}`}
            >
              <FileUpIcon />
              Import
            </Button>
            <Button
              variant="ghost"
              size="icon-sm"
              aria-label={`Rename ${account.name}`}
              onClick={() => setEditing(true)}
            >
              <PencilIcon />
            </Button>
            <Button
              variant="ghost"
              size="icon-sm"
              aria-label={`Delete ${account.name}`}
              onClick={handleDelete}
            >
              <Trash2Icon />
            </Button>
          </>
        )}
      </header>
      {error ? (
        <ErrorMessage className="px-4 pb-3">{error}</ErrorMessage>
      ) : null}
      {imports.length === 0 ? (
        <p className="border-t px-4 py-3 text-[13px] text-muted-foreground">
          No Imports yet. Import an export from this broker account to fill it.
        </p>
      ) : (
        <ul aria-label="Imports" className="divide-y border-t">
          {imports.map((item) => (
            <li
              key={item.id}
              className={cn(
                "flex min-h-11 items-center gap-2.5 px-4 py-2",
                item.id === highlightImport && "bg-muted/50"
              )}
            >
              <FileTextIcon
                aria-hidden
                className="size-3.5 shrink-0 text-muted-foreground"
              />
              <div className="flex min-w-0 flex-1 flex-col gap-0.5">
                <span className="truncate text-[13px] font-medium">
                  {item.fileName}
                </span>
                <span className="truncate text-xs text-muted-foreground">
                  {item.importedAt} UTC · {item.newRows} new rows
                </span>
              </div>
              <Button
                variant="ghost"
                size="icon-sm"
                aria-label={`Delete Import ${item.fileName}`}
                onClick={() => handleDeleteImport(item)}
              >
                <Trash2Icon />
              </Button>
            </li>
          ))}
        </ul>
      )}
    </section>
  )
}

/** Renames an Account; shows the core's rejection message inline. */
function RenameForm({
  initialName,
  onSubmit,
  onCancel,
}: {
  initialName: string
  onSubmit: (name: string) => Promise<void>
  onCancel: () => void
}) {
  const [name, setName] = useState(initialName)
  const [error, setError] = useState<string>()
  const [pending, setPending] = useState(false)

  async function handleSubmit(event: FormEvent) {
    event.preventDefault()
    setPending(true)
    try {
      await onSubmit(name)
      setError(undefined)
    } catch (caught) {
      setError((caught as Error).message)
    } finally {
      setPending(false)
    }
  }

  return (
    <form onSubmit={handleSubmit} className="flex flex-1 flex-col gap-1">
      <div className="flex gap-2">
        <Input
          value={name}
          onChange={(event) => setName(event.target.value)}
          aria-label="Account name"
          aria-invalid={error !== undefined}
          autoFocus
        />
        <Button type="submit" disabled={pending || !name.trim()}>
          <CheckIcon />
          Save
        </Button>
        <Button type="button" variant="ghost" onClick={onCancel}>
          <XIcon />
          Cancel
        </Button>
      </div>
      {error ? <ErrorMessage>{error}</ErrorMessage> : null}
    </form>
  )
}
