import { describe, expect, test } from "bun:test"

import {
  baseCurrencyForLocales,
  initialBaseCurrency,
} from "@/lib/locale-currency"

describe("baseCurrencyForLocales", () => {
  test("is the currency of the locale's region", () => {
    expect(baseCurrencyForLocales(["nl-NL"])).toBe("EUR")
    expect(baseCurrencyForLocales(["en-GB"])).toBe("GBP")
    expect(baseCurrencyForLocales(["en-US"])).toBe("USD")
    expect(baseCurrencyForLocales(["de-CH"])).toBe("CHF")
    expect(baseCurrencyForLocales(["sv-SE"])).toBe("SEK")
    expect(baseCurrencyForLocales(["ja-JP"])).toBe("JPY")
  })

  test("infers the likely region of a bare language", () => {
    expect(baseCurrencyForLocales(["nl"])).toBe("EUR")
    expect(baseCurrencyForLocales(["pl"])).toBe("PLN")
    expect(baseCurrencyForLocales(["en"])).toBe("USD")
  })

  test("uses the first locale whose currency can be a Base Currency", () => {
    expect(baseCurrencyForLocales(["ar-EG", "en-GB"])).toBe("GBP")
  })

  test("falls back to EUR without a usable locale", () => {
    expect(baseCurrencyForLocales([])).toBe("EUR")
    expect(baseCurrencyForLocales(["ar-EG"])).toBe("EUR")
    expect(baseCurrencyForLocales(["not a locale!"])).toBe("EUR")
  })
})

describe("initialBaseCurrency", () => {
  test("is the stored Base Currency once the user has chosen one", () => {
    expect(
      initialBaseCurrency({ baseCurrency: "USD", baseCurrencyChosen: true }, [
        "nl-NL",
      ])
    ).toBe("USD")
  })

  test("is the locale's currency while the Base Currency is the default", () => {
    expect(
      initialBaseCurrency({ baseCurrency: "EUR", baseCurrencyChosen: false }, [
        "en-GB",
      ])
    ).toBe("GBP")
  })

  test("is the locale's currency when the settings are unknown", () => {
    expect(initialBaseCurrency(undefined, ["en-GB"])).toBe("GBP")
  })
})
