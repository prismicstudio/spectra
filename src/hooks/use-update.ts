import { useSyncExternalStore } from "react"

import { getSettings } from "@/api/settings"
import {
  type AvailableUpdate,
  checkForUpdate,
  installUpdate,
} from "@/api/updates"

/** The update check shared by the prompt and Settings. */
export type UpdateState =
  | { status: "idle" }
  | { status: "checking" }
  | { status: "upToDate" }
  | {
      status: "available"
      update: AvailableUpdate
      prompt: boolean
      /** Why the last install attempt failed. */
      error?: string
    }
  | { status: "installing"; update: AvailableUpdate }
  | { status: "failed"; error: string }

let state: UpdateState = { status: "idle" }
const listeners = new Set<() => void>()

function set(next: UpdateState) {
  state = next
  for (const listener of listeners) listener()
}

/**
 * Asks for a newer version. A found update opens the prompt. `quiet` checks
 * (on launch) leave the state as it was when they fail: an unreachable
 * server is no news to show.
 */
export async function checkForUpdates({ quiet = false } = {}) {
  if (state.status === "checking" || state.status === "installing") return
  const before = state
  set({ status: "checking" })
  try {
    const update = await checkForUpdate()
    set(
      update
        ? { status: "available", update, prompt: true }
        : { status: "upToDate" }
    )
  } catch (caught) {
    set(quiet ? before : { status: "failed", error: (caught as Error).message })
  }
}

/** Checks once on launch, unless turned off or under Offline Mode. */
export function startUpdateCheck() {
  void getSettings().then(
    (settings) => {
      if (settings.updateChecks && !settings.offlineMode)
        void checkForUpdates({ quiet: true })
    },
    () => undefined
  )
}

/** Closes the prompt; Settings still shows the update. */
export function dismissUpdatePrompt() {
  if (state.status === "available") set({ ...state, prompt: false })
}

/** Opens the prompt again for the update found. */
export function showUpdatePrompt() {
  if (state.status === "available") set({ ...state, prompt: true })
}

/** Installs the update found and restarts; on failure the prompt stays open. */
export async function installAvailableUpdate() {
  if (state.status !== "available") return
  const { update } = state
  set({ status: "installing", update })
  try {
    await installUpdate()
  } catch (caught) {
    set({
      status: "available",
      update,
      prompt: true,
      error: (caught as Error).message,
    })
  }
}

function subscribe(listener: () => void) {
  listeners.add(listener)
  return () => listeners.delete(listener)
}

export function useUpdate() {
  return useSyncExternalStore(subscribe, () => state)
}
