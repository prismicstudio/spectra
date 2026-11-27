/**
 * PROTOTYPE (throwaway): which design variant is on screen.
 *
 * Question: "What should Spectra look like?" Three structurally different
 * light-first directions for the app shell and Dashboard, switchable via
 * `?variant=` (e.g. `#/?variant=b`). `current` is today's design for
 * comparison. Screenshots that informed the directions live in `reference/`.
 *
 * The choice is kept in localStorage too, because sidebar links drop the
 * search param when navigating between screens.
 */
import { useEffect, useSyncExternalStore } from "react"

export const VARIANTS = [
  { key: "current", name: "Current design" },
  { key: "a", name: "Spectrum" },
  { key: "b", name: "Inspector" },
  { key: "c", name: "Statement" },
] as const

export type VariantKey = (typeof VARIANTS)[number]["key"]

const STORAGE_KEY = "prototype:design-variant"
const listeners = new Set<() => void>()

function isVariant(value: string | null): value is VariantKey {
  return VARIANTS.some((v) => v.key === value)
}

function fromUrl(): VariantKey | null {
  const query = window.location.hash.split("?")[1] ?? ""
  const value = new URLSearchParams(query).get("variant")
  return isVariant(value) ? value : null
}

function read(): VariantKey {
  const url = fromUrl()
  if (url) return url
  try {
    const stored = localStorage.getItem(STORAGE_KEY)
    if (isVariant(stored)) return stored
  } catch {
    // Storage unavailable: fall through to the default.
  }
  return "a"
}

export function setVariant(key: VariantKey) {
  try {
    localStorage.setItem(STORAGE_KEY, key)
  } catch {
    // Ignore: the URL still carries it.
  }
  const [path] = window.location.hash.replace(/^#/, "").split("?")
  window.history.replaceState(null, "", `#${path || "/"}?variant=${key}`)
  listeners.forEach((l) => l())
}

function subscribe(listener: () => void) {
  listeners.add(listener)
  window.addEventListener("hashchange", listener)
  return () => {
    listeners.delete(listener)
    window.removeEventListener("hashchange", listener)
  }
}

export function useVariant(): VariantKey {
  const variant = useSyncExternalStore(subscribe, read)

  // Variants are light-first and carry their own tokens (variants.css).
  useEffect(() => {
    const root = document.documentElement
    if (variant === "current") {
      delete root.dataset.proto
      return
    }
    root.dataset.proto = variant
    const wasDark = root.classList.contains("dark")
    root.classList.remove("dark")
    return () => {
      if (wasDark) root.classList.add("dark")
    }
  }, [variant])

  return variant
}
