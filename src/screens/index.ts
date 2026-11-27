import {
  ArrowLeftRightIcon,
  BriefcaseIcon,
  CoinsIcon,
  FileUpIcon,
  LayoutDashboardIcon,
  SettingsIcon,
} from "lucide-react"

import type { UiContribution } from "@/app/registry"
import { AllocationSection } from "@/components/allocation-section"
import { PortfolioSummaryCards } from "@/components/portfolio-summary-cards"
import { ValueHistoryChart } from "@/components/value-history-chart"
import { DashboardScreen } from "./dashboard"
import { DividendsScreen } from "./dividends"
import { HoldingDetailScreen } from "./holding-detail"
import { HoldingsScreen } from "./holdings"
import { ImportScreen } from "./import"
import { SettingsScreen } from "./settings"
import { TransactionsScreen } from "./transactions"

/** Spectra's own UI, registered exactly like an Extension's would be. */
export const coreUi: UiContribution = {
  id: "core",
  routes: [
    { path: "", title: "Dashboard", component: DashboardScreen },
    { path: "holdings", title: "Holdings", component: HoldingsScreen },
    {
      path: "holdings/:isin",
      title: "Holding",
      component: HoldingDetailScreen,
    },
    {
      path: "transactions",
      title: "Transactions",
      component: TransactionsScreen,
    },
    { path: "dividends", title: "Dividends", component: DividendsScreen },
    { path: "import", title: "Import", component: ImportScreen },
    { path: "settings", title: "Settings", component: SettingsScreen },
  ],
  navigation: [
    {
      path: "",
      title: "Dashboard",
      icon: LayoutDashboardIcon,
      group: "main",
      order: 10,
    },
    {
      path: "holdings",
      title: "Holdings",
      icon: BriefcaseIcon,
      group: "main",
      order: 20,
    },
    {
      path: "transactions",
      title: "Transactions",
      icon: ArrowLeftRightIcon,
      group: "main",
      order: 30,
    },
    {
      path: "dividends",
      title: "Dividends",
      icon: CoinsIcon,
      group: "main",
      order: 40,
    },
    {
      path: "import",
      title: "Import",
      icon: FileUpIcon,
      group: "main",
      order: 50,
    },
    {
      path: "settings",
      title: "Settings",
      icon: SettingsIcon,
      group: "footer",
      order: 10,
    },
  ],
  dashboardWidgets: [
    { id: "core.summary", component: PortfolioSummaryCards, order: 10 },
    { id: "core.value-history", component: ValueHistoryChart, order: 20 },
    { id: "core.allocation", component: AllocationSection, order: 30 },
  ],
}
