import type { ReactNode } from "react"

import { ErrorMessage } from "@/components/status-message"
import { TitleBar } from "@/components/title-bar"
import { useAccounts } from "@/hooks/use-accounts"
import { Onboarding } from "@/screens/onboarding"

/**
 * Shows onboarding instead of `children` (the app shell) while there is no
 * Account, whatever the route. The shared Account list is the only signal,
 * so onboarding returns whenever it becomes empty again (last Account
 * deleted, all data deleted, an empty backup restored).
 */
export function OnboardingGate({ children }: { children: ReactNode }) {
  const { accounts, loadError } = useAccounts()

  if (accounts === undefined) {
    // The window has no native decorations: keep the title bar's controls.
    return (
      <div className="flex h-full flex-col bg-canvas [--titlebar-height:--spacing(12)]">
        <TitleBar />
        {loadError ? (
          <ErrorMessage detail={loadError.message} className="p-6">
            Could not load Accounts.
          </ErrorMessage>
        ) : null}
      </div>
    )
  }
  return accounts.length === 0 ? <Onboarding /> : children
}
