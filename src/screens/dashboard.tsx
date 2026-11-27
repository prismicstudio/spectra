import { useRegistry } from "@/app/registry-context"
import { RequiresImports } from "@/components/requires-imports"

/** Stacks every registered Dashboard widget (core's and Extensions'). */
export function DashboardScreen() {
  const { dashboardWidgets } = useRegistry()
  return (
    <RequiresImports>
      <div className="flex flex-col gap-4 p-4 lg:p-6">
        {dashboardWidgets.map((widget) => (
          <widget.component key={widget.id} />
        ))}
      </div>
    </RequiresImports>
  )
}
