import type { AllocationDimension, AllocationSlice } from "@/api/allocation"

/** The allocation dimensions, in the order the switch shows them. */
export const DIMENSIONS: { value: AllocationDimension; label: string }[] = [
  { value: "holding", label: "Holding" },
  { value: "currency", label: "Currency" },
  { value: "assetType", label: "Asset type" },
  { value: "domicile", label: "Domicile" },
  { value: "sector", label: "Sector" },
]

const SPECTRUM_SIZE = 8
/** The untagged / unknown bucket: neutral, so it never reads as a category. */
const UNKNOWN_COLOR = "var(--muted-foreground)"

/**
 * One colour per slice (slices arrive largest first): the spectrum tokens in
 * order, starting again past the eighth, and neutral for the unknown bucket.
 * The unknown bucket doesn't use up a hue.
 */
export function sliceColors(slices: readonly AllocationSlice[]): string[] {
  let hue = 0
  return slices.map((slice) => {
    if (slice.key === null) return UNKNOWN_COLOR
    return `var(--spectrum-${(hue++ % SPECTRUM_SIZE) + 1})`
  })
}

const regionNames = (() => {
  try {
    return new Intl.DisplayNames(undefined, { type: "region" })
  } catch {
    return undefined
  }
})()

/** Display text of a slice; domicile codes become country names. */
export function sliceLabel(
  dimension: AllocationDimension,
  slice: AllocationSlice
) {
  if (dimension !== "domicile" || !slice.key) return slice.label
  let name: string | undefined
  try {
    name = regionNames?.of(slice.key)
  } catch {
    name = undefined
  }
  return name && name !== slice.key ? `${name} (${slice.key})` : slice.key
}
