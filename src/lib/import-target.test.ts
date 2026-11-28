import { describe, expect, test } from "bun:test"

import type { Account } from "@/api/accounts"
import {
  accountNameProblem,
  importFlowHref,
  importTarget,
  initialTargetChoice,
  NEW_ACCOUNT,
  overridesAllowed,
  uniqueAccountName,
} from "@/lib/import-target"

const main: Account = { id: 1, name: "Main", broker: "DEGIRO" }
const degiro: Account = { id: 2, name: "DEGIRO", broker: "DEGIRO" }

describe("initialTargetChoice", () => {
  test("is New Account… when there are no Accounts", () => {
    expect(initialTargetChoice([], null)).toBe(NEW_ACCOUNT)
    expect(initialTargetChoice([], "1")).toBe(NEW_ACCOUNT)
  })

  test("is the Account the URL names", () => {
    expect(initialTargetChoice([main, degiro], "2")).toBe(2)
  })

  test("is New Account… when the URL names no Account, or an unknown one", () => {
    expect(initialTargetChoice([main], null)).toBe(NEW_ACCOUNT)
    expect(initialTargetChoice([main], "7")).toBe(NEW_ACCOUNT)
    expect(initialTargetChoice([main], "main")).toBe(NEW_ACCOUNT)
  })
})

describe("importTarget", () => {
  test("is the chosen Account", () => {
    expect(importTarget(2, "ignored")).toEqual({
      kind: "existing",
      accountId: 2,
    })
  })

  test("is a new Account with the trimmed name", () => {
    expect(importTarget(NEW_ACCOUNT, "  My DEGIRO ")).toEqual({
      kind: "new",
      name: "My DEGIRO",
    })
  })
})

describe("overridesAllowed", () => {
  test("only into an existing Account, which stores them", () => {
    expect(overridesAllowed(1)).toBe(true)
    expect(overridesAllowed(NEW_ACCOUNT)).toBe(false)
  })
})

describe("uniqueAccountName", () => {
  test("is the Broker when no Account has that name", () => {
    expect(uniqueAccountName("DEGIRO", [main])).toBe("DEGIRO")
  })

  test("is numbered when the Broker's name is taken, ignoring case", () => {
    expect(uniqueAccountName("DEGIRO", [degiro])).toBe("DEGIRO 2")
    expect(
      uniqueAccountName("DEGIRO", [
        { ...degiro, name: "degiro" },
        { id: 3, name: "DEGIRO 2", broker: null },
      ])
    ).toBe("DEGIRO 3")
  })
})

describe("accountNameProblem", () => {
  test("accepts a free name", () => {
    expect(accountNameProblem("Savings", [main])).toBeUndefined()
  })

  test("rejects a blank name", () => {
    expect(accountNameProblem("   ", [main])).toBe(
      "Give the new Account a name."
    )
  })

  test("rejects a taken name, ignoring case and surrounding spaces", () => {
    expect(accountNameProblem(" main ", [main])).toBe(
      "An Account named “main” already exists."
    )
  })
})

describe("importFlowHref", () => {
  test("opens the import flow on New Account… without an Account", () => {
    expect(importFlowHref()).toBe("/import")
  })

  test("names the Account to preselect", () => {
    expect(importFlowHref(2)).toBe("/import?account=2")
  })

  test("preselects that Account when the flow opens", () => {
    const search = new URL(importFlowHref(2), "http://x").searchParams
    expect(initialTargetChoice([main, degiro], search.get("account"))).toBe(2)
  })
})
