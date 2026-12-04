import {
  ArrowLeftRightIcon,
  BriefcaseIcon,
  CoinsIcon,
  LayoutDashboardIcon,
  SettingsIcon,
  WalletCardsIcon,
} from "lucide-react"

import type { UiContribution } from "@/app/registry"
import { PortfolioHeadline } from "@/components/dashboard/portfolio-headline"
import { ReturnAndCapital } from "@/components/dashboard/return-capital"
import { ValueChart } from "@/components/dashboard/value-chart"
import { AccountsScreen, AddAccountButton } from "./accounts"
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
    {
      path: "accounts",
      title: "Accounts",
      component: AccountsScreen,
      actions: AddAccountButton,
    },
    // The import flow: opened from an Account or "Add Account", not the sidebar.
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
      path: "accounts",
      title: "Accounts",
      icon: WalletCardsIcon,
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
    { id: "core.summary", component: PortfolioHeadline, order: 10 },
    {
      id: "core.value-history",
      component: ValueChart,
      order: 20,
      placement: "main",
    },
    {
      id: "core.return-capital",
      component: ReturnAndCapital,
      order: 30,
      placement: "side",
    },
  ],
}
