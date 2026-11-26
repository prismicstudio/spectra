import type { ComponentType } from "react"
import type { LucideIcon } from "lucide-react"

export type NavGroup = "main" | "footer"

/**
 * A screen of the app: a route plus, optionally, a sidebar entry.
 * Core screens and (later) Extensions register through the same shape.
 */
export interface Screen {
  /** Route path without leading slash; `""` is the start screen. */
  path: string
  title: string
  icon: LucideIcon
  component: ComponentType
  nav?: { group: NavGroup; order: number }
}

export interface Registry {
  screens: readonly Screen[]
  navigation(group: NavGroup): Screen[]
}

export function createRegistry(screens: readonly Screen[]): Registry {
  const paths = new Set<string>()
  for (const screen of screens) {
    if (paths.has(screen.path)) {
      throw new Error(`Two screens registered for path "/${screen.path}"`)
    }
    paths.add(screen.path)
  }

  return {
    screens,
    navigation: (group) =>
      screens
        .filter((screen) => screen.nav?.group === group)
        .sort((a, b) => a.nav!.order - b.nav!.order),
  }
}

export function screenHref(screen: Pick<Screen, "path">) {
  return `/${screen.path}`
}
