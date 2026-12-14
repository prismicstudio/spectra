import { useEffect } from "react"
import { HashRouter, Navigate, Outlet, Route, Routes } from "react-router"

import { OnboardingGate } from "@/app/onboarding-gate"
import type { Registry, ScreenRoute } from "@/app/registry"
import { RegistryContext } from "@/app/registry-context"
import { AppShell, ScreenHeader } from "@/components/app-shell"
import { TooltipProvider } from "@/components/ui/tooltip"
import { UpdateDialog } from "@/components/update-dialog"
import { startAutoRefresh } from "@/hooks/use-market-data"
import { startUpdateCheck } from "@/hooks/use-update"

export default function App({ registry }: { registry: Registry }) {
  useEffect(startAutoRefresh, [])
  useEffect(startUpdateCheck, [])
  return (
    <RegistryContext value={registry}>
      <TooltipProvider>
        <HashRouter>
          <Routes>
            <Route element={<Shell registry={registry} />}>
              {registry.routes.map((screen) => (
                <Route
                  key={screen.path}
                  index={screen.path === ""}
                  path={screen.path || undefined}
                  element={<ScreenPage screen={screen} />}
                />
              ))}
              <Route path="*" element={<Navigate to="/" replace />} />
            </Route>
          </Routes>
        </HashRouter>
        <UpdateDialog />
      </TooltipProvider>
    </RegistryContext>
  )
}

/** The app shell around every route, or onboarding while there is no Account. */
function Shell({ registry }: { registry: Registry }) {
  return (
    <OnboardingGate>
      <AppShell registry={registry}>
        <Outlet />
      </AppShell>
    </OnboardingGate>
  )
}

function ScreenPage({ screen }: { screen: ScreenRoute }) {
  return (
    <>
      <ScreenHeader
        title={screen.title}
        actions={screen.actions ? <screen.actions /> : undefined}
      />
      <div className="flex min-h-0 flex-1 flex-col overflow-y-auto">
        <screen.component />
      </div>
    </>
  )
}
