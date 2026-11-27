import { getCurrentWindow, type Window } from "@tauri-apps/api/window"
import { Copy, Minus, Square, X, type LucideIcon } from "lucide-react"
import { useEffect, useState, type ReactNode } from "react"

import { cn } from "@/lib/utils"

/**
 * The window's title bar, drawn by the app on the canvas across the top of
 * the window. The only place that talks to the Tauri window API.
 *
 * - The whole bar is a drag region (`deep`, so children drag too); Tauri's
 *   injected script also toggles maximize on double-click. Buttons are
 *   skipped by that script, so they click normally.
 * - Windows and Linux: the window has no native decorations, so the bar
 *   carries minimize, maximize/restore and close.
 * - macOS: the window keeps native decorations with an overlay title bar
 *   (`tauri.macos.conf.json`). The traffic lights sit at the bar's left
 *   edge, positioned to centre in `--titlebar-height` (48px: y 17), and
 *   `children` move right to clear them.
 *
 * `children` (the sidebar header) fill the left of the bar.
 */
export function TitleBar({ children }: { children?: ReactNode }) {
  return (
    <div
      data-tauri-drag-region="deep"
      className="flex h-(--titlebar-height) shrink-0 items-stretch bg-canvas"
    >
      <div
        className={cn(
          "flex min-w-0 flex-1 items-center",
          // Traffic lights: three 12px buttons 8px apart from x 20 end at
          // 72px; with the children's own 20px padding this leaves 12px.
          IS_MAC && "pl-16"
        )}
      >
        {children}
      </div>
      {!IS_MAC && <WindowControls />}
    </div>
  )
}

const IS_MAC =
  typeof navigator !== "undefined" &&
  /Macintosh|Mac OS X/.test(navigator.userAgent)

/**
 * The current Tauri window, or null outside Tauri (plain `vite` in a
 * browser), where `getCurrentWindow()` would throw.
 */
function currentWindow(): Window | null {
  try {
    return getCurrentWindow()
  } catch {
    return null
  }
}

function WindowControls() {
  const maximized = useMaximized()
  const run = (action: (win: Window) => Promise<void>) => () => {
    const win = currentWindow()
    if (win) void action(win)
  }
  return (
    <div className="flex">
      <ControlButton
        label="Minimize"
        icon={Minus}
        onClick={run((win) => win.minimize())}
      />
      <ControlButton
        label={maximized ? "Restore" : "Maximize"}
        icon={maximized ? Copy : Square}
        iconClassName={maximized ? "-scale-x-100 size-3.5" : "size-3"}
        onClick={run((win) => win.toggleMaximize())}
      />
      <ControlButton
        label="Close"
        icon={X}
        onClick={run((win) => win.close())}
        className="hover:bg-window-close hover:text-window-close-foreground active:bg-window-close/85"
      />
    </div>
  )
}

/**
 * Whether the window is maximized, kept in sync on every resize so the icon
 * also follows maximizing by double-click or an OS shortcut.
 */
function useMaximized() {
  const [maximized, setMaximized] = useState(false)
  useEffect(() => {
    const win = currentWindow()
    if (!win) return
    let alive = true
    let unlisten: (() => void) | undefined
    const sync = () => {
      win
        .isMaximized()
        .then((value) => {
          if (alive) setMaximized(value)
        })
        .catch(() => {})
    }
    sync()
    win
      .onResized(sync)
      .then((stop) => {
        if (alive) unlisten = stop
        else stop()
      })
      .catch(() => {})
    return () => {
      alive = false
      unlisten?.()
    }
  }, [])
  return maximized
}

function ControlButton({
  label,
  icon: Icon,
  iconClassName = "size-4",
  className,
  onClick,
}: {
  label: string
  icon: LucideIcon
  iconClassName?: string
  className?: string
  onClick: () => void
}) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      onClick={onClick}
      className={cn(
        "flex w-[46px] items-center justify-center text-muted-foreground transition-colors outline-none",
        "hover:bg-foreground/8 hover:text-foreground active:bg-foreground/12",
        "focus-visible:bg-foreground/8 focus-visible:text-foreground focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset",
        className
      )}
    >
      <Icon aria-hidden strokeWidth={1.5} className={iconClassName} />
    </button>
  )
}
