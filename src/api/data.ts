import { z } from "zod"

import { command } from "@/lib/ipc"

/** The database file, or `null` when running on an in-memory database. */
export function databasePath() {
  return command("database_path", z.string().nullable())
}

/** Writes a consistent copy of the database to `path`. */
export function backupDatabase(path: string) {
  return command("backup_database", z.null(), { path })
}

/** Replaces all data with the backup at `path` (migrated if older). */
export function restoreDatabase(path: string) {
  return command("restore_database", z.null(), { path })
}

/** Empties the database, as on first launch. */
export function deleteAllData() {
  return command("delete_all_data", z.null())
}
