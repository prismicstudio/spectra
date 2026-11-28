import { useEffect, useState, type FormEvent } from "react"
import { ask, open, save } from "@tauri-apps/plugin-dialog"
import {
  ArchiveRestoreIcon,
  CheckIcon,
  DownloadIcon,
  PencilIcon,
  Trash2Icon,
  XIcon,
} from "lucide-react"

import { accountBrokerLabel, type Account } from "@/api/accounts"
import {
  backupDatabase,
  databasePath,
  deleteAllData,
  restoreDatabase,
} from "@/api/data"
import type { ImportSummary } from "@/api/imports"
import { GeneralSettings, PrivacySettings } from "@/components/general-settings"
import { MarketDataSettings } from "@/components/market-data-settings"
import {
  ItemList,
  SettingRow,
  SettingRows,
  SettingsSection,
} from "@/components/settings-section"
import { ErrorMessage } from "@/components/status-message"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { useAccounts } from "@/hooks/use-accounts"
import { useImports } from "@/hooks/use-imports"

/** File extension of backups; any SQLite file name is accepted on restore. */
const BACKUP_EXTENSION = "spectra"

export function SettingsScreen() {
  const accounts = useAccounts()
  const imports = useImports()

  return (
    <div className="flex flex-col pb-4">
      <GeneralSettings />
      <AccountsSection
        {...accounts}
        remove={async (id) => {
          await accounts.remove(id)
          await imports.reload()
        }}
      />
      <ImportsSection {...imports} accounts={accounts.accounts} />
      <MarketDataSettings />
      <PrivacySettings />
      <DataSection />
    </div>
  )
}

/** Asks the user to confirm a destructive action in a native dialog. */
function confirmDestructive(title: string, message: string, okLabel: string) {
  return ask(message, {
    title,
    kind: "warning",
    okLabel,
    cancelLabel: "Cancel",
  })
}

function AccountsSection({
  accounts,
  loadError,
  create,
  rename,
  remove,
}: ReturnType<typeof useAccounts>) {
  return (
    <SettingsSection
      title="Accounts"
      description="One Account per broker account. Every Import lands in an Account, and all Accounts together make up your Portfolio."
    >
      {loadError ? (
        <ErrorMessage detail={loadError.message}>
          Could not load Accounts.
        </ErrorMessage>
      ) : accounts === undefined ? null : accounts.length === 0 ? (
        <p className="text-[13px] text-muted-foreground">No Accounts yet.</p>
      ) : (
        <ItemList>
          {accounts.map((account) => (
            <AccountRow
              key={account.id}
              account={account}
              onRename={rename}
              onDelete={remove}
            />
          ))}
        </ItemList>
      )}
      <div className="max-w-md">
        <NameForm
          submitLabel="Create Account"
          placeholder="Account name, e.g. DEGIRO"
          onSubmit={create}
        />
      </div>
    </SettingsSection>
  )
}

function AccountRow({
  account,
  onRename,
  onDelete,
}: {
  account: Account
  onRename: (id: Account["id"], name: string) => Promise<void>
  onDelete: (id: Account["id"]) => Promise<void>
}) {
  const [editing, setEditing] = useState(false)
  const [error, setError] = useState<string>()

  async function handleDelete() {
    const confirmed = await confirmDestructive(
      `Delete ${account.name}?`,
      `This deletes the Account "${account.name}" with all its Imports and Transactions. This cannot be undone.`,
      "Delete Account"
    )
    if (!confirmed) return
    try {
      await onDelete(account.id)
    } catch (caught) {
      setError((caught as Error).message)
    }
  }

  return (
    <li className="flex min-h-11 items-center gap-2 py-1.5">
      {editing ? (
        <NameForm
          initialName={account.name}
          submitLabel="Save"
          onSubmit={async (name) => {
            await onRename(account.id, name)
            setEditing(false)
          }}
          onCancel={() => setEditing(false)}
        />
      ) : (
        <>
          <span className="flex min-w-0 flex-1 items-center gap-2">
            <span className="truncate text-[13px] font-medium">
              {account.name}
            </span>
            {account.broker ? (
              <Badge variant="secondary">{accountBrokerLabel(account)}</Badge>
            ) : (
              <span className="text-xs text-muted-foreground">
                {accountBrokerLabel(account)}
              </span>
            )}
          </span>
          {error ? <ErrorMessage>{error}</ErrorMessage> : null}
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
    </li>
  )
}

function ImportsSection({
  imports,
  loadError,
  remove,
  accounts,
}: ReturnType<typeof useImports> & { accounts: Account[] | undefined }) {
  const [error, setError] = useState<string>()
  const accountName = (id: Account["id"]) =>
    accounts?.find((account) => account.id === id)?.name ?? "Unknown Account"

  async function handleDelete(item: ImportSummary) {
    const confirmed = await confirmDestructive(
      `Delete ${item.fileName}?`,
      `This deletes the Import of "${item.fileName}" into ${accountName(item.accountId)} with its ${item.newRows} rows, and rebuilds that Account's Transactions without them. This cannot be undone.`,
      "Delete Import"
    )
    if (!confirmed) return
    try {
      await remove(item.id)
      setError(undefined)
    } catch (caught) {
      setError((caught as Error).message)
    }
  }

  return (
    <SettingsSection
      title="Imports"
      description="Every export file you imported. Deleting one removes its rows and rebuilds its Account from the rows that remain."
    >
      {loadError ? (
        <ErrorMessage detail={loadError.message}>
          Could not load Imports.
        </ErrorMessage>
      ) : imports === undefined ? null : imports.length === 0 ? (
        <p className="text-[13px] text-muted-foreground">No Imports yet.</p>
      ) : (
        <ItemList>
          {imports.map((item) => (
            <li key={item.id} className="flex min-h-11 items-center gap-2 py-2">
              <div className="flex min-w-0 flex-1 flex-col gap-0.5">
                <span className="truncate text-[13px] font-medium">
                  {item.fileName}
                </span>
                <span className="truncate text-xs text-muted-foreground">
                  {accountName(item.accountId)} · {item.broker} ·{" "}
                  {item.importedAt} UTC · {item.newRows} new rows
                </span>
              </div>
              <Button
                variant="ghost"
                size="icon-sm"
                aria-label={`Delete Import ${item.fileName}`}
                onClick={() => handleDelete(item)}
              >
                <Trash2Icon />
              </Button>
            </li>
          ))}
        </ItemList>
      )}
      {error ? <ErrorMessage>{error}</ErrorMessage> : null}
    </SettingsSection>
  )
}

function DataSection() {
  const [path, setPath] = useState<string | null>()
  const [pathError, setPathError] = useState<string>()
  const [status, setStatus] = useState<string>()
  const [error, setError] = useState<string>()
  const [pending, setPending] = useState(false)

  useEffect(() => {
    databasePath().then(setPath, (caught: Error) =>
      setPathError(caught.message)
    )
  }, [])

  async function run(action: () => Promise<string | undefined>) {
    setPending(true)
    setError(undefined)
    setStatus(undefined)
    try {
      setStatus(await action())
    } catch (caught) {
      setError((caught as Error).message)
    } finally {
      setPending(false)
    }
  }

  const backup = () =>
    run(async () => {
      const date = new Date().toISOString().slice(0, 10)
      const target = await save({
        title: "Back up Spectra data",
        defaultPath: `spectra-backup-${date}.${BACKUP_EXTENSION}`,
        filters: [{ name: "Spectra backup", extensions: [BACKUP_EXTENSION] }],
      })
      if (target === null) return undefined
      await backupDatabase(target)
      return `Backed up to ${target}`
    })

  const restore = () =>
    run(async () => {
      const source = await open({
        title: "Restore Spectra data from a backup",
        multiple: false,
        directory: false,
        filters: [
          {
            name: "Spectra backup",
            extensions: [BACKUP_EXTENSION, "db", "sqlite"],
          },
        ],
      })
      if (source === null) return undefined
      const confirmed = await confirmDestructive(
        "Replace all data?",
        `Restoring replaces all current Accounts, Imports and Transactions with the contents of ${source}. Back up first if you want to keep them.`,
        "Restore"
      )
      if (!confirmed) return undefined
      await restoreDatabase(source)
      // Every screen holds data loaded before the restore: start afresh.
      window.location.reload()
      return undefined
    })

  const deleteAll = () =>
    run(async () => {
      const confirmed = await confirmDestructive(
        "Delete all data?",
        "This deletes every Account, Import and Transaction. Spectra starts over as on first launch. This cannot be undone.",
        "Delete everything"
      )
      if (!confirmed) return undefined
      await deleteAllData()
      window.location.reload()
      return undefined
    })

  return (
    <SettingsSection
      title="Data"
      description="All your data lives in one file on this computer. Back it up, restore it, or start over."
    >
      <SettingRows>
        <SettingRow label="Database file" className="items-start">
          {pathError ? (
            <ErrorMessage detail={pathError}>
              Could not read the location.
            </ErrorMessage>
          ) : (
            <code className="max-w-sm rounded-md bg-muted px-2 py-1 font-mono text-xs break-all select-text">
              {path === undefined ? "…" : (path ?? "In memory (not saved)")}
            </code>
          )}
        </SettingRow>
        <SettingRow
          label="Backup"
          hint="A copy of everything, to keep or to move Spectra to another computer."
        >
          <Button variant="outline" disabled={pending} onClick={backup}>
            <DownloadIcon />
            Back up…
          </Button>
          <Button variant="outline" disabled={pending} onClick={restore}>
            <ArchiveRestoreIcon />
            Restore…
          </Button>
        </SettingRow>
        <SettingRow
          label="Delete all data"
          hint="Every Account, Import and Transaction. Spectra starts over as on first launch."
        >
          <Button variant="destructive" disabled={pending} onClick={deleteAll}>
            <Trash2Icon />
            Delete all data
          </Button>
        </SettingRow>
      </SettingRows>
      {status ? (
        <p role="status" className="text-[13px] text-muted-foreground">
          {status}
        </p>
      ) : null}
      {error ? <ErrorMessage>{error}</ErrorMessage> : null}
    </SettingsSection>
  )
}

/** A single-name form; shows the core's rejection message inline. */
function NameForm({
  initialName = "",
  placeholder,
  submitLabel,
  onSubmit,
  onCancel,
}: {
  initialName?: string
  placeholder?: string
  submitLabel: string
  onSubmit: (name: string) => Promise<void>
  onCancel?: () => void
}) {
  const [name, setName] = useState(initialName)
  const [error, setError] = useState<string>()
  const [pending, setPending] = useState(false)

  async function handleSubmit(event: FormEvent) {
    event.preventDefault()
    setPending(true)
    try {
      await onSubmit(name)
      setName(initialName)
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
          placeholder={placeholder}
          aria-label="Account name"
          aria-invalid={error !== undefined}
          autoFocus={onCancel !== undefined}
        />
        <Button type="submit" disabled={pending || !name.trim()}>
          {onCancel ? <CheckIcon /> : null}
          {submitLabel}
        </Button>
        {onCancel ? (
          <Button type="button" variant="ghost" onClick={onCancel}>
            <XIcon />
            Cancel
          </Button>
        ) : null}
      </div>
      {error ? <ErrorMessage>{error}</ErrorMessage> : null}
    </form>
  )
}
