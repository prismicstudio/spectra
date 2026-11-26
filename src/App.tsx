import { useEffect, type CSSProperties } from "react"
import { HashRouter, Navigate, Outlet, Route, Routes } from "react-router"

import { createRegistry, type Registry, type Screen } from "@/app/registry"
import { AppSidebar } from "@/components/app-sidebar"
import { SiteHeader } from "@/components/site-header"
import { SidebarInset, SidebarProvider } from "@/components/ui/sidebar"
import { TooltipProvider } from "@/components/ui/tooltip"
import { startAutoRefresh } from "@/hooks/use-market-data"
import { coreScreens } from "@/screens"

const registry = createRegistry(coreScreens)

export default function App() {
  useEffect(startAutoRefresh, [])
  return (
    <TooltipProvider>
      <HashRouter>
        <Routes>
          <Route element={<Shell registry={registry} />}>
            {registry.screens.map((screen) => (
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
  )
}

function Shell({ registry }: { registry: Registry }) {
  return (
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
  )
}

function ScreenPage({ screen }: { screen: Screen }) {
  return (
    <>
      <SiteHeader title={screen.title} />
      <div className="flex flex-1 flex-col">
        <screen.component />
      </div>
    </>
  )
}
