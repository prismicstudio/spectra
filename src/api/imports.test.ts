import { describe, expect, test } from "bun:test"

import { ImportReportSchema } from "@/api/imports"

describe("ImportReport", () => {
  const report = {
    importId: null,
    suggestedAccountName: null,
    broker: "DEGIRO",
    exportKind: "Account statement",
    fileName: "Account.csv",
    columns: [],
    totalRows: 0,
    newRows: 0,
    duplicateRows: 0,
    firstDate: null,
    lastDate: null,
    rowsByType: [],
    unclassified: [],
    warnings: [],
  }

  test("names the Account the Import landed in", () => {
    expect(
      ImportReportSchema.parse({ ...report, importId: 4, accountId: 3 })
        .accountId
    ).toBe(3)
  })

  test("suggests a name while previewing into a new Account", () => {
    expect(
      ImportReportSchema.parse({
        ...report,
        accountId: null,
        suggestedAccountName: "DEGIRO 2",
      }).suggestedAccountName
    ).toBe("DEGIRO 2")
  })

  test("has no Account while previewing into a new Account", () => {
    expect(
      ImportReportSchema.parse({ ...report, accountId: null }).accountId
    ).toBeNull()
  })
})
