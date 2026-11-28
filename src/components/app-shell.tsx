import type { ReactNode } from "react"
import { NavLink } from "react-router"

import { href, type NavItem, type Registry } from "@/app/registry"
import { TitleBar } from "@/components/title-bar"
import { cn } from "@/lib/utils"

/**
 * The Spectrum shell: a flat sidebar on the canvas and the screen content on
 * one rounded, bordered sheet beside it. Navigation comes entirely from the
 * registry (ADR 0005), so Extension nav items appear without changes.
 *
 * The window title bar is the top band of the canvas and doubles as the
 * sidebar header: the wordmark sits in it, so the canvas runs edge to edge
 * and the sheet starts right below it.
 *
 * Layout vars, set on the shell root so every part lines up to them:
 * - `--titlebar-height`: the title bar, equal to `--shell-header-height`.
 * - `--shell-header-height`: the slim screen header at the top of the sheet.
 *   The first nav row sits level with it.
 * - `--shell-gap`: canvas margin right of and below the sheet.
 */
export function AppShell({
  registry,
  children,
}: {
  registry: Registry
  children: ReactNode
}) {
  return (
    <div className="flex h-full flex-col bg-canvas text-foreground [--shell-gap:--spacing(2)] [--shell-header-height:--spacing(12)] [--titlebar-height:var(--shell-header-height)]">
      <TitleBar>
        <Wordmark />
      </TitleBar>
      <div className="flex min-h-0 flex-1">
        <aside className="flex w-56 shrink-0 flex-col px-3 pt-2 pb-3">
          <Nav label="Main" items={registry.navigation("main")} />
          <Nav
            label="Footer"
            items={registry.navigation("footer")}
            className="mt-auto"
          />
        </aside>
        <main className="flex min-w-0 flex-1 flex-col pr-(--shell-gap) pb-(--shell-gap)">
          <div className="flex min-h-0 flex-1 flex-col overflow-hidden rounded-xl border bg-background shadow-xs">
            {children}
          </div>
        </main>
      </div>
    </div>
  )
}

/** Slim header at the top of the sheet carrying the screen title. */
export function ScreenHeader({
  title,
  actions,
}: {
  title: string
  /** At the end of the header, e.g. the screen's main button. */
  actions?: ReactNode
}) {
  return (
    <header className="flex h-(--shell-header-height) shrink-0 items-center justify-between gap-4 border-b px-6">
      <h1 className="truncate text-[14px] font-medium">{title}</h1>
      {actions ? (
        <div className="flex shrink-0 items-center gap-2">{actions}</div>
      ) : null}
    </header>
  )
}

/** The sidebar header, in the title bar: lined up with the nav icons. */
export function Wordmark() {
  return (
    <div className="flex items-center gap-2.5 px-5">
      <SpectrumMark />
      <span className="text-[15px] font-semibold tracking-tight">Spectra</span>
    </div>
  )
}

const MARK_BARS = [
  "bg-spectrum-1",
  "bg-spectrum-2",
  "bg-spectrum-3",
  "bg-spectrum-4",
  "bg-spectrum-5",
  "bg-spectrum-6",
]

/** Six thin bars in the first spectrum hues, of uneven height. */
function SpectrumMark() {
  return (
    <span className="flex h-4 items-end gap-0.5" aria-hidden>
      {MARK_BARS.map((bar, i) => (
        <span
          key={bar}
          className={cn("w-[3px] rounded-full", bar)}
          style={{ height: `${55 + ((i * 37) % 45)}%` }}
        />
      ))}
    </span>
  )
}

function Nav({
  label,
  items,
  className,
}: {
  label: string
  items: NavItem[]
  className?: string
}) {
  if (items.length === 0) return null
  return (
    <nav aria-label={label} className={className}>
      <ul className="flex flex-col gap-0.5">
        {items.map((item) => (
          <li key={item.path}>
            <NavRow item={item} />
          </li>
        ))}
      </ul>
    </nav>
  )
}

function NavRow({ item }: { item: NavItem }) {
  return (
    <NavLink
      to={href(item.path)}
      end={item.path === ""}
      className={({ isActive }) =>
        cn(
          "group/nav flex h-8 items-center gap-2.5 rounded-md px-2 text-[13.5px] text-sidebar-foreground transition-colors outline-none",
          "hover:bg-sidebar-accent hover:text-sidebar-accent-foreground",
          "focus-visible:ring-2 focus-visible:ring-ring",
          isActive &&
            "bg-background font-medium text-foreground shadow-[0_0_0_1px_var(--border)] hover:bg-background hover:text-foreground"
        )
      }
    >
      <item.icon
        aria-hidden
        className="size-4 shrink-0 opacity-70 group-aria-[current=page]/nav:text-primary group-aria-[current=page]/nav:opacity-100"
      />
      <span className="truncate">{item.title}</span>
    </NavLink>
  )
}
