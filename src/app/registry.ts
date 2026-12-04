import type { ComponentType } from "react"
import type { LucideIcon } from "lucide-react"

export type NavGroup = "main" | "footer"

/** A routed screen. `path` has no leading slash; `""` is the start screen. */
export interface ScreenRoute {
  path: string
  /** Shown in the header. */
  title: string
  component: ComponentType
  /** The screen's actions, shown at the end of the header (e.g. a button). */
  actions?: ComponentType
}

/** A sidebar entry linking to a route. */
export interface NavItem {
  /** Route path it links to (no leading slash). */
  path: string
  title: string
  icon: LucideIcon
  group: NavGroup
  /** Position within its group, ascending. Core uses multiples of 10. */
  order: number
}

/**
 * Where a Dashboard widget sits on wide windows: across the whole Dashboard
 * (`full`), or in the wide main column (`main`) with a `side` widget in the
 * narrow column beside it. Narrow windows stack everything full width.
 */
export type DashboardPlacement = "full" | "main" | "side"

/** A self-loading section stacked on the Dashboard. */
export interface DashboardWidget {
  /** Unique id; Extensions prefix theirs with the Extension id. */
  id: string
  component: ComponentType
  /** Position on the Dashboard, ascending. Core uses multiples of 10. */
  order: number
  /** Defaults to `full`. */
  placement?: DashboardPlacement
}

/**
 * What core or an Extension adds to the UI (ADR 0005). Core's own screens go
 * through exactly this shape; see `docs/extensions.md`.
 */
export interface UiContribution {
  /** `"core"` or the Extension id. */
  id: string
  routes?: readonly ScreenRoute[]
  navigation?: readonly NavItem[]
  dashboardWidgets?: readonly DashboardWidget[]
}

export interface Registry {
  routes: readonly ScreenRoute[]
  navigation(group: NavGroup): NavItem[]
  dashboardWidgets: readonly DashboardWidget[]
}

export function createRegistry(
  contributions: readonly UiContribution[]
): Registry {
  const ids = new Set<string>()
  for (const { id } of contributions) {
    if (ids.has(id)) throw new Error(`Two UI contributions with id "${id}"`)
    ids.add(id)
  }

  const routes = contributions.flatMap((c) => c.routes ?? [])
  const navigation = contributions.flatMap((c) => c.navigation ?? [])
  const widgets = contributions.flatMap((c) => c.dashboardWidgets ?? [])

  unique(routes, (r) => r.path, "route for path /")
  unique(widgets, (w) => w.id, "Dashboard widget")
  const paths = new Set(routes.map((r) => r.path))
  for (const item of navigation) {
    if (!paths.has(item.path)) {
      throw new Error(
        `Navigation item "${item.title}" links to unknown /${item.path}`
      )
    }
  }

  const byOrder = (a: { order: number }, b: { order: number }) =>
    a.order - b.order

  return {
    routes,
    navigation: (group) =>
      navigation.filter((item) => item.group === group).sort(byOrder),
    dashboardWidgets: [...widgets].sort(byOrder),
  }
}

function unique<T>(
  items: readonly T[],
  key: (item: T) => string,
  what: string
) {
  const seen = new Set<string>()
  for (const item of items) {
    const k = key(item)
    if (seen.has(k)) throw new Error(`Two registered for ${what}${k}`)
    seen.add(k)
  }
}

export function href(path: string) {
  return `/${path}`
}
