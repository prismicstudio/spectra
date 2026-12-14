import { DownloadIcon, ExternalLinkIcon } from "lucide-react"

import { ErrorMessage } from "@/components/status-message"
import { Button, buttonVariants } from "@/components/ui/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import {
  dismissUpdatePrompt,
  installAvailableUpdate,
  useUpdate,
} from "@/hooks/use-update"

/**
 * The prompt for a newer version: its release notes, and either "Install and
 * restart" or, for a copy that cannot update itself, a download link.
 */
export function UpdateDialog() {
  const state = useUpdate()
  const open =
    (state.status === "available" && state.prompt) ||
    state.status === "installing"
  if (state.status !== "available" && state.status !== "installing") {
    return null
  }
  const { update } = state
  const installing = state.status === "installing"
  const error = state.status === "available" ? state.error : undefined

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!next && !installing) dismissUpdatePrompt()
      }}
    >
      <DialogContent className="sm:max-w-lg" showCloseButton={!installing}>
        <DialogHeader>
          <DialogTitle>Spectra {update.version} is available</DialogTitle>
          <DialogDescription>
            You have {update.currentVersion}.{" "}
            {update.installable
              ? "Spectra downloads the update, checks its signature and restarts. Your data stays as it is."
              : "This copy of Spectra cannot update itself: download the new version and install it like the first time. Your data stays as it is."}
          </DialogDescription>
        </DialogHeader>
        {update.notes ? (
          <div className="max-h-[50vh] overflow-y-auto rounded-md bg-muted px-3 py-2 text-xs leading-relaxed whitespace-pre-wrap select-text">
            {update.notes}
          </div>
        ) : null}
        {error ? (
          <ErrorMessage detail={error}>The update failed.</ErrorMessage>
        ) : null}
        <DialogFooter>
          <Button
            variant="outline"
            disabled={installing}
            onClick={dismissUpdatePrompt}
          >
            Later
          </Button>
          {update.installable ? (
            <Button
              disabled={installing}
              onClick={() => void installAvailableUpdate()}
            >
              <DownloadIcon />
              {installing ? "Installing…" : "Install and restart"}
            </Button>
          ) : (
            <a
              href={update.releaseUrl}
              className={buttonVariants()}
              onClick={dismissUpdatePrompt}
            >
              <ExternalLinkIcon />
              Download
            </a>
          )}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
