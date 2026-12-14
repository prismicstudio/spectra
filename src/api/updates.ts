import { z } from "zod"

import { command } from "@/lib/ipc"

/** Mirrors `AvailableUpdate` in `src-tauri/src/updates.rs`. */
export const AvailableUpdateSchema = z.object({
  version: z.string(),
  currentVersion: z.string(),
  /** Release notes, as Markdown. */
  notes: z.string().nullable(),
  /** Whether Spectra can install it itself, rather than the user downloading it. */
  installable: z.boolean(),
  releaseUrl: z.string(),
})

export type AvailableUpdate = z.infer<typeof AvailableUpdateSchema>

/** A newer version than the running one, or `null`. Fails under Offline Mode. */
export function checkForUpdate() {
  return command("check_for_update", AvailableUpdateSchema.nullable())
}

/** Downloads and installs the update the last check found, then restarts. */
export function installUpdate() {
  return command("install_update", z.null())
}
