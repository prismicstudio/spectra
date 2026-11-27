import { AllocationSection } from "@/components/allocation-section"
import { PortfolioSummaryCards } from "@/components/portfolio-summary-cards"
import { RequiresImports } from "@/components/requires-imports"
import { ValueHistoryChart } from "@/components/value-history-chart"

export function DashboardScreen() {
  return (
    <RequiresImports>
      <div className="flex flex-col gap-4 p-4 lg:p-6">
        <PortfolioSummaryCards />
        <ValueHistoryChart />
        <AllocationSection />
      </div>
    </RequiresImports>
  )
}
