import { useEffect, type CSSProperties } from "react"
import { HashRouter, Navigate, Outlet, Route, Routes } from "react-router"

import type { Registry, ScreenRoute } from "@/app/registry"
import { RegistryContext } from "@/app/registry-context"
import { AppSidebar } from "@/components/app-sidebar"
import { SiteHeader } from "@/components/site-header"
import { SidebarInset, SidebarProvider } from "@/components/ui/sidebar"
import { TooltipProvider } from "@/components/ui/tooltip"
import { startAutoRefresh } from "@/hooks/use-market-data"
import { RequiresImports } from "@/components/requires-imports"
// PROTOTYPE (throwaway): design variants, see src/prototype/design-variants.
import {
  PrototypeSwitcher,
  useVariant,
  VARIANT_UI,
} from "@/prototype/design-variants"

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
  const variant = useVariant()
  if (variant !== "current") {
    const V = VARIANT_UI[variant]
    return (
      <>
        <V.Shell registry={registry}>
          <Outlet />
        </V.Shell>
        <PrototypeSwitcher current={variant} />
      </>
    )
  }
  return (
    <>
      <PrototypeSwitcher current={variant} />
      <SidebarProvider
        style={
          {
            "--sidebar-width": "calc(var(--spacing) * 60)",
            "--header-height": "calc(var(--spacing) * 12)",
          } as CSSProperties
        }
      >
        <AppSidebar registry={registry} variant="inset" />
        <SidebarInset>
          <Outlet />
        </SidebarInset>
      </SidebarProvider>
    </>
  )
}

function ScreenPage({ screen }: { screen: ScreenRoute }) {
  const variant = useVariant()
  if (variant !== "current") {
    const V = VARIANT_UI[variant]
    if (screen.path === "") {
      return (
        <RequiresImports>
          {variant !== "c" && <V.Header title={screen.title} />}
          <V.Dashboard />
        </RequiresImports>
      )
    }
    return (
      <>
        <V.Header title={screen.title} />
        <div className="flex min-h-0 flex-1 flex-col overflow-auto">
          <screen.component />
        </div>
      </>
    )
  }
  return (
    <>
      <SiteHeader title={screen.title} />
      <div className="flex flex-1 flex-col">
        <screen.component />
      </div>
    </>
  )
}
