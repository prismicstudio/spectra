import { describe, expect, test } from "bun:test"

import type { AllocationSlice } from "@/api/allocation"
import { sliceColors } from "./allocation"

const slice = (key: string | null, percent: string): AllocationSlice => ({
  key,
  label: key ?? "Untagged",
  value: { amount: "1", currency: "EUR" },
  percent,
})

describe("sliceColors", () => {
  test("gives slices the spectrum in order, largest first", () => {
    expect(sliceColors([slice("A", "60"), slice("B", "40")])).toEqual([
      "var(--spectrum-1)",
      "var(--spectrum-2)",
    ])
  })

  test("paints the unknown bucket neutral without skipping a hue", () => {
    expect(
      sliceColors([slice("A", "50"), slice(null, "30"), slice("B", "20")])
    ).toEqual([
      "var(--spectrum-1)",
      "var(--muted-foreground)",
      "var(--spectrum-2)",
    ])
  })

  test("starts the spectrum again past eight slices", () => {
    const slices = Array.from({ length: 10 }, (_, i) => slice(`S${i}`, "10"))
    const colors = sliceColors(slices)
    expect(colors[7]).toBe("var(--spectrum-8)")
    expect(colors[8]).toBe("var(--spectrum-1)")
    expect(colors[9]).toBe("var(--spectrum-2)")
  })
})
