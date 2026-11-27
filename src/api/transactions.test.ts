import { describe, expect, test } from "bun:test"

import {
  TransactionTypeSchema,
  transactionTypeColors,
  transactionTypeLabels,
} from "@/api/transactions"

const stylesheet = await Bun.file(
  new URL("../index.css", import.meta.url)
).text()

/** The declarations inside the first `selector { … }` block of the stylesheet. */
function block(selector: string): string {
  const start = stylesheet.indexOf(`${selector} {`)
  if (start === -1) throw new Error(`No ${selector} block in index.css`)
  return stylesheet.slice(start, stylesheet.indexOf("}", start))
}

describe("Transaction Types", () => {
  test.each(TransactionTypeSchema.options)("%s has a label", (type) => {
    expect(transactionTypeLabels[type]).toBeString()
    expect(transactionTypeLabels[type].length).toBeGreaterThan(0)
  })

  test.each(TransactionTypeSchema.options)(
    "%s has a colour token defined in light and dark",
    (type) => {
      const token = transactionTypeColors[type].match(/^var\((--tx-[\w-]+)\)$/)
      expect(token).not.toBeNull()
      const name = token![1]
      expect(block(":root")).toContain(`${name}:`)
      expect(block(".dark")).toContain(`${name}:`)
    }
  )

  test("every Transaction Type has its own colour", () => {
    const colors = TransactionTypeSchema.options.map(
      (type) => transactionTypeColors[type]
    )
    expect(new Set(colors).size).toBe(colors.length)
  })
})
