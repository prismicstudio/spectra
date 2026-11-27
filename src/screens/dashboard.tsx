import { cn } from "cn"

import type { DashboardPlacement } from "@/app/registry"
import { useRegistry } from "@/app/registry-context"
import { RequiresImports } from "@/components/requires-imports"

const placementClass: Record<DashboardPlacement, string> = {
  full: "lg:col-span-2",
  main: "lg:col-start-1 lg:border-r",
  side: "lg:col-start-2",
}

/**
 * Lays out every registered Dashboard widget (core's and Extensions') as
 * sections on the sheet, divided by hairlines. On wide windows a `main`
 * widget and the next `side` widget share a row.
 */
export function DashboardScreen() {
  const { dashboardWidgets } = useRegistry()
  return (
    <RequiresImports>
      <div className="grid grid-flow-row-dense lg:grid-cols-[minmax(0,1fr)_340px]">
        {dashboardWidgets.map((widget, i) => (
          <div
            key={widget.id}
            className={cn(
              "min-w-0 px-sheet py-section",
              i === 0 ? "pt-8 pb-7" : "border-t",
              placementClass[widget.placement ?? "full"]
            )}
          >
            <widget.component />
          </div>
        ))}
      </div>
    </RequiresImports>
  )
}
