import { useEffect, useState } from "react"
import { getVersion } from "@tauri-apps/api/app"
import { RefreshCwIcon } from "lucide-react"

import { getSettings, setUpdateChecks, type Settings } from "@/api/settings"
import {
  SettingRow,
  SettingRows,
  SettingsSection,
} from "@/components/settings-section"
import { ErrorMessage } from "@/components/status-message"
import { Button } from "@/components/ui/button"
import { Checkbox } from "@/components/ui/checkbox"
import {
  checkForUpdates,
  showUpdatePrompt,
  type UpdateState,
  useUpdate,
} from "@/hooks/use-update"

/** The running version, checking for a newer one, and the check on launch. */
export function UpdateSettings() {
  const update = useUpdate()
  const [version, setVersion] = useState<string>()
  const [settings, setSettings] = useState<Settings>()
  const [pending, setPending] = useState(false)
  const [error, setError] = useState<string>()

  useEffect(() => {
    getVersion().then(setVersion, () => undefined)
    getSettings()
      .then(setSettings)
      .catch((caught: Error) => setError(caught.message))
  }, [])

  async function changeChecks(enabled: boolean) {
    setPending(true)
    setError(undefined)
    try {
      await setUpdateChecks(enabled)
      setSettings(await getSettings())
    } catch (caught) {
      setError((caught as Error).message)
    } finally {
      setPending(false)
    }
  }

  const offline = settings?.offlineMode ?? false
  const busy = update.status === "checking" || update.status === "installing"

  return (
    <SettingsSection
      title="Updates"
      description="New versions come from Spectra's GitHub Releases and are verified with Spectra's signing key before they are installed."
    >
      <SettingRows>
        <SettingRow
          label="Version"
          hint={
            offline
              ? "Offline Mode is on: Spectra does not check for updates."
              : status(update)
          }
        >
          <span className="text-[13px] text-muted-foreground tabular-nums">
            {version ?? "…"}
          </span>
          {update.status === "available" ? (
            <Button onClick={showUpdatePrompt}>
              Update to {update.update.version}
            </Button>
          ) : (
            <Button
              variant="outline"
              disabled={busy || offline || !settings}
              onClick={() => void checkForUpdates()}
            >
              <RefreshCwIcon />
              Check for updates
            </Button>
          )}
        </SettingRow>
        <SettingRow
          label="Check automatically"
          hint="Look for a new version each time Spectra starts. Never in Offline Mode."
        >
          <Checkbox
            aria-label="Check for updates automatically"
            checked={settings?.updateChecks ?? false}
            disabled={pending || !settings}
            onCheckedChange={(checked) => void changeChecks(checked)}
          />
        </SettingRow>
      </SettingRows>
      {update.status === "failed" ? (
        <ErrorMessage detail={update.error}>
          Could not check for updates.
        </ErrorMessage>
      ) : null}
      {error ? <ErrorMessage>{error}</ErrorMessage> : null}
    </SettingsSection>
  )
}

function status(update: UpdateState): string | undefined {
  switch (update.status) {
    case "checking":
      return "Checking…"
    case "upToDate":
      return "You have the latest version."
    case "available":
    case "installing":
      return `Version ${update.update.version} is available.`
    default:
      return undefined
  }
}
