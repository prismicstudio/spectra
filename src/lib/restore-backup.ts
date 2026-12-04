import { open } from "@tauri-apps/plugin-dialog"

import { restoreDatabase } from "@/api/data"
import { confirmDestructive } from "@/lib/confirm"

/** File extension of backups; any SQLite file name is accepted on restore. */
export const BACKUP_EXTENSION = "spectra"

/**
 * Asks for a backup file and, once the user confirms replacing all data,
 * restores it. Resolves `true` when data was restored, `false` when the
 * user cancelled.
 */
export async function restoreFromBackup(): Promise<boolean> {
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
  if (source === null) return false
  const confirmed = await confirmDestructive(
    "Replace all data?",
    `Restoring replaces all current Accounts, Imports and Transactions with the contents of ${source}. Back up first if you want to keep them.`,
    "Restore"
  )
  if (!confirmed) return false
  await restoreDatabase(source)
  return true
}
