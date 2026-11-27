import { AllocationSection } from "@/components/allocation-section"
import { RequiresImports } from "@/components/requires-imports"

export function DashboardScreen() {
  return (
    <RequiresImports>
      <div className="flex flex-col gap-4 p-4 lg:p-6">
        <AllocationSection />
      </div>
    </RequiresImports>
  )
}
