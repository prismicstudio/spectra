/** PROTOTYPE (throwaway): floating bar to flip between design variants. */
import { useEffect } from "react"

import { setVariant, VARIANTS, type VariantKey } from "./variant"

export function PrototypeSwitcher({ current }: { current: VariantKey }) {
  const index = VARIANTS.findIndex((v) => v.key === current)
  const step = (delta: number) =>
    setVariant(
      VARIANTS[(index + delta + VARIANTS.length) % VARIANTS.length].key
    )

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement | null
      if (
        target?.closest("input, textarea, select, [contenteditable='true']")
      ) {
        return
      }
      if (event.key === "ArrowLeft") step(-1)
      if (event.key === "ArrowRight") step(1)
    }
    window.addEventListener("keydown", onKey)
    return () => window.removeEventListener("keydown", onKey)
  })

  if (!import.meta.env.DEV) return null

  const v = VARIANTS[index]
  return (
    <div
      style={{
        position: "fixed",
        bottom: 16,
        left: "50%",
        transform: "translateX(-50%)",
        zIndex: 1000,
        display: "flex",
        alignItems: "center",
        gap: 4,
        padding: 4,
        borderRadius: 999,
        background: "#ff2d87",
        color: "white",
        font: "600 13px/1 system-ui, sans-serif",
        boxShadow: "0 6px 24px rgba(255, 45, 135, 0.45)",
      }}
    >
      <SwitchButton label="Previous variant" onClick={() => step(-1)}>
        ‹
      </SwitchButton>
      <span style={{ padding: "0 10px", whiteSpace: "nowrap" }}>
        Prototype {v.key.toUpperCase()} ({v.name})
      </span>
      <SwitchButton label="Next variant" onClick={() => step(1)}>
        ›
      </SwitchButton>
    </div>
  )
}

function SwitchButton({
  label,
  onClick,
  children,
}: {
  label: string
  onClick: () => void
  children: string
}) {
  return (
    <button
      type="button"
      aria-label={label}
      onClick={onClick}
      style={{
        width: 28,
        height: 28,
        borderRadius: 999,
        border: 0,
        background: "rgba(255,255,255,0.2)",
        color: "white",
        fontSize: 18,
        cursor: "pointer",
      }}
    >
      {children}
    </button>
  )
}
