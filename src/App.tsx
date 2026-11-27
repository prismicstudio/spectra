import { useEffect } from "react"
import { HashRouter, Navigate, Outlet, Route, Routes } from "react-router"

import type { Registry, ScreenRoute } from "@/app/registry"
import { RegistryContext } from "@/app/registry-context"
import { AppShell, ScreenHeader } from "@/components/app-shell"
import { TooltipProvider } from "@/components/ui/tooltip"
import { startAutoRefresh } from "@/hooks/use-market-data"

export default function App({ registry }: { registry: Registry }) {
  useEffect(startAutoRefresh, [])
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
      </TooltipProvider>
    </RegistryContext>
  )
}

function Shell({ registry }: { registry: Registry }) {
  return (
    <AppShell registry={registry}>
      <Outlet />
    </AppShell>
  )
}

function ScreenPage({ screen }: { screen: ScreenRoute }) {
  return (
    <>
      <ScreenHeader title={screen.title} />
      <div className="flex min-h-0 flex-1 flex-col overflow-y-auto">
        <screen.component />
      </div>
    </>
  )
}
