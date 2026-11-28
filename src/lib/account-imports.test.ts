import { describe, expect, test } from "bun:test"

import type { ImportSummary } from "@/api/imports"
import { importsByAccount } from "@/lib/account-imports"

function anImport(id: number, accountId: number): ImportSummary {
  return {
    id,
    accountId,
    broker: "DEGIRO",
    exportKind: "Account statement",
    fileName: `export-${id}.csv`,
    importedAt: "2026-11-28 10:00:00",
    newRows: 10,
  }
}

describe("importsByAccount", () => {
  test("gives each Account its own Imports, in listed order", () => {
    const byAccount = importsByAccount([
      anImport(5, 1),
      anImport(4, 2),
      anImport(3, 1),
    ])
    expect(byAccount(1).map((i) => i.id)).toEqual([5, 3])
    expect(byAccount(2).map((i) => i.id)).toEqual([4])
  })

  test("gives an Account without Imports none", () => {
    expect(importsByAccount([anImport(1, 1)])(9)).toEqual([])
    expect(importsByAccount([])(1)).toEqual([])
  })
})
