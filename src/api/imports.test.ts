import { describe, expect, test } from "bun:test"

import { brokerMismatchMessage, ImportReportSchema } from "@/api/imports"

describe("brokerMismatchMessage", () => {
  test("names the Account, its Broker and the export's Broker", () => {
    expect(
      brokerMismatchMessage("Main", { account: "DEGIRO", file: "Test Broker" })
    ).toBe(
      "This is a Test Broker export, but Main is a DEGIRO Account. Choose a Test Broker Account or New Account…, or a file exported from DEGIRO."
    )
  })
})

describe("ImportReport", () => {
  const report = {
    importId: null,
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

  test("has no Account while previewing into a new Account", () => {
    expect(
      ImportReportSchema.parse({ ...report, accountId: null }).accountId
    ).toBeNull()
  })
})
