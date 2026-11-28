import { describe, expect, test } from "bun:test"

import {
  baseCurrencyForLocales,
  baseCurrencyForSystem,
  initialBaseCurrency,
} from "@/lib/locale-currency"

describe("baseCurrencyForSystem", () => {
  test("is the currency of the time zone's region, whatever the UI language", () => {
    expect(
      baseCurrencyForSystem({
        timeZone: "Europe/Amsterdam",
        locales: ["en-US"],
      })
    ).toBe("EUR")
  })

  test("covers the time zones of each Base Currency's regions", () => {
    const cases: [string, string][] = [
      ["America/New_York", "USD"],
      ["America/Los_Angeles", "USD"],
      ["America/Puerto_Rico", "USD"],
      ["Europe/London", "GBP"],
      ["Europe/Jersey", "GBP"],
      ["Europe/Berlin", "EUR"],
      ["Europe/Brussels", "EUR"],
      ["Europe/Dublin", "EUR"],
      ["Atlantic/Canary", "EUR"],
      ["Europe/Zurich", "CHF"],
      ["Europe/Copenhagen", "DKK"],
      ["Europe/Oslo", "NOK"],
      ["Europe/Stockholm", "SEK"],
      ["Europe/Warsaw", "PLN"],
      ["Europe/Prague", "CZK"],
      ["Europe/Budapest", "HUF"],
      ["Europe/Bucharest", "RON"],
      ["Europe/Istanbul", "TRY"],
      ["Atlantic/Reykjavik", "ISK"],
      ["America/Toronto", "CAD"],
      ["America/Mexico_City", "MXN"],
      ["America/Sao_Paulo", "BRL"],
      ["Australia/Sydney", "AUD"],
      ["Pacific/Auckland", "NZD"],
      ["Asia/Tokyo", "JPY"],
      ["Asia/Seoul", "KRW"],
      ["Asia/Shanghai", "CNY"],
      ["Asia/Hong_Kong", "HKD"],
      ["Asia/Singapore", "SGD"],
      ["Asia/Kolkata", "INR"],
      ["Asia/Calcutta", "INR"],
      ["Asia/Jakarta", "IDR"],
      ["Asia/Kuala_Lumpur", "MYR"],
      ["Asia/Manila", "PHP"],
      ["Asia/Bangkok", "THB"],
      ["Asia/Jerusalem", "ILS"],
      ["Africa/Johannesburg", "ZAR"],
    ]
    for (const [timeZone, currency] of cases) {
      expect([
        timeZone,
        baseCurrencyForSystem({ timeZone, locales: ["ar-EG"] }),
      ]).toEqual([timeZone, currency])
    }
  })

  test("falls back to the locales' currency for an unknown or absent time zone", () => {
    expect(
      baseCurrencyForSystem({ timeZone: "Africa/Cairo", locales: ["en-GB"] })
    ).toBe("GBP")
    expect(baseCurrencyForSystem({ timeZone: "UTC", locales: ["en-US"] })).toBe(
      "USD"
    )
    expect(baseCurrencyForSystem({ locales: ["ja-JP"] })).toBe("JPY")
  })

  test("falls back to EUR without a usable time zone or locale", () => {
    expect(baseCurrencyForSystem({ timeZone: "Etc/UTC", locales: [] })).toBe(
      "EUR"
    )
  })
})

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
  const amsterdam = { timeZone: "Europe/Amsterdam", locales: ["en-US"] }

  test("is the stored Base Currency once the user has chosen one", () => {
    expect(
      initialBaseCurrency(
        { baseCurrency: "USD", baseCurrencyChosen: true },
        amsterdam
      )
    ).toBe("USD")
  })

  test("is the system's currency while the Base Currency is the default", () => {
    expect(
      initialBaseCurrency(
        { baseCurrency: "USD", baseCurrencyChosen: false },
        amsterdam
      )
    ).toBe("EUR")
  })

  test("is the system's currency when the settings are unknown", () => {
    expect(initialBaseCurrency(undefined, amsterdam)).toBe("EUR")
  })
})
