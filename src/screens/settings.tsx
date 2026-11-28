import { useEffect, useState } from "react"
import { open, save } from "@tauri-apps/plugin-dialog"
import { ArchiveRestoreIcon, DownloadIcon, Trash2Icon } from "lucide-react"

import {
  backupDatabase,
  databasePath,
  deleteAllData,
  restoreDatabase,
} from "@/api/data"
import { GeneralSettings, PrivacySettings } from "@/components/general-settings"
import { MarketDataSettings } from "@/components/market-data-settings"
import {
  SettingRow,
  SettingRows,
  SettingsSection,
} from "@/components/settings-section"
import { ErrorMessage } from "@/components/status-message"
import { Button } from "@/components/ui/button"
import { confirmDestructive } from "@/lib/confirm"

/** File extension of backups; any SQLite file name is accepted on restore. */
const BACKUP_EXTENSION = "spectra"

export function SettingsScreen() {
  return (
    <div className="flex flex-col pb-4">
      <GeneralSettings />
      <MarketDataSettings />
      <PrivacySettings />
      <DataSection />
    </div>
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
