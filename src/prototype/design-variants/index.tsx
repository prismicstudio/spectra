/** PROTOTYPE (throwaway): the variant UIs, keyed like `?variant=`. */
import type { ComponentType, ReactNode } from "react"

import type { Registry } from "@/app/registry"
import { DashboardA, HeaderA, ShellA } from "./variant-a"
import { DashboardB, HeaderB, ShellB } from "./variant-b"
import { DashboardC, HeaderC, ShellC } from "./variant-c"
import "./variants.css"

export interface VariantUi {
  Shell: ComponentType<{ registry: Registry; children: ReactNode }>
  Header: ComponentType<{ title: string }>
  Dashboard: ComponentType
}

export const VARIANT_UI: Record<"a" | "b" | "c", VariantUi> = {
  a: { Shell: ShellA, Header: HeaderA, Dashboard: DashboardA },
  b: { Shell: ShellB, Header: HeaderB, Dashboard: DashboardB },
  c: { Shell: ShellC, Header: HeaderC, Dashboard: DashboardC },
}

export { PrototypeSwitcher } from "./switcher"
export { useVariant } from "./variant"
export { installMockIpc } from "./mock-ipc"
