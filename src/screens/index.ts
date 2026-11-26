import {
  ArrowLeftRightIcon,
  BriefcaseIcon,
  CoinsIcon,
  FileUpIcon,
  LayoutDashboardIcon,
  SettingsIcon,
} from "lucide-react"

import type { Screen } from "@/app/registry"
import { DashboardScreen } from "./dashboard"
import { DividendsScreen } from "./dividends"
import { HoldingDetailScreen } from "./holding-detail"
import { HoldingsScreen } from "./holdings"
import { ImportScreen } from "./import"
import { SettingsScreen } from "./settings"
import { TransactionsScreen } from "./transactions"

/** Spectra's own screens, registered like any Extension's would be. */
export const coreScreens: Screen[] = [
  {
    path: "",
    title: "Dashboard",
    icon: LayoutDashboardIcon,
    component: DashboardScreen,
    nav: { group: "main", order: 10 },
  },
  {
    path: "holdings",
    title: "Holdings",
    icon: BriefcaseIcon,
    component: HoldingsScreen,
    nav: { group: "main", order: 20 },
  },
  {
    path: "holdings/:isin",
    title: "Holding",
    icon: BriefcaseIcon,
    component: HoldingDetailScreen,
  },
  {
    path: "transactions",
    title: "Transactions",
    icon: ArrowLeftRightIcon,
    component: TransactionsScreen,
    nav: { group: "main", order: 30 },
  },
  {
    path: "dividends",
    title: "Dividends",
    icon: CoinsIcon,
    component: DividendsScreen,
    nav: { group: "main", order: 40 },
  },
  {
    path: "import",
    title: "Import",
    icon: FileUpIcon,
    component: ImportScreen,
    nav: { group: "main", order: 50 },
  },
  {
    path: "settings",
    title: "Settings",
    icon: SettingsIcon,
    component: SettingsScreen,
    nav: { group: "footer", order: 10 },
  },
]
