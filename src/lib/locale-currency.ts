import { BASE_CURRENCIES, type Settings } from "@/api/settings"

type BaseCurrency = (typeof BASE_CURRENCIES)[number]

/** The Base Currency when no locale suggests one. */
const FALLBACK: BaseCurrency = "EUR"

const EURO_AREA = [
  "AD",
  "AT",
  "BE",
  "CY",
  "DE",
  "EE",
  "ES",
  "FI",
  "FR",
  "GR",
  "HR",
  "IE",
  "IT",
  "LT",
  "LU",
  "LV",
  "MC",
  "ME",
  "MT",
  "NL",
  "PT",
  "SI",
  "SK",
  "SM",
  "VA",
  "XK",
]

/** The currency of each region whose currency can be a Base Currency. */
const REGION_CURRENCY: Record<string, BaseCurrency> = {
  ...Object.fromEntries(EURO_AREA.map((region) => [region, "EUR"])),
  AU: "AUD",
  BR: "BRL",
  CA: "CAD",
  CH: "CHF",
  LI: "CHF",
  CN: "CNY",
  CZ: "CZK",
  DK: "DKK",
  FO: "DKK",
  GL: "DKK",
  GB: "GBP",
  GG: "GBP",
  IM: "GBP",
  JE: "GBP",
  HK: "HKD",
  HU: "HUF",
  ID: "IDR",
  IL: "ILS",
  IN: "INR",
  IS: "ISK",
  JP: "JPY",
  KR: "KRW",
  MX: "MXN",
  MY: "MYR",
  NO: "NOK",
  NZ: "NZD",
  PH: "PHP",
  PL: "PLN",
  RO: "RON",
  SE: "SEK",
  SG: "SGD",
  TH: "THB",
  TR: "TRY",
  US: "USD",
  PR: "USD",
  ZA: "ZAR",
}

/** The region of `locale` (likely region for a bare language), if any. */
function region(locale: string): string | undefined {
  try {
    return new Intl.Locale(locale).maximize().region
  } catch {
    return undefined
  }
}

/**
 * The Base Currency to preselect for the system `locales` (e.g.
 * `navigator.languages`): the currency of the first locale's region that
 * can be a Base Currency, else EUR.
 */
export function baseCurrencyForLocales(
  locales: readonly string[]
): BaseCurrency {
  for (const locale of locales) {
    const currency = REGION_CURRENCY[region(locale) ?? ""]
    if (currency) return currency
  }
  return FALLBACK
}

/**
 * The Base Currency to preselect in onboarding: the stored one if the user
 * has chosen it (e.g. they deleted their last Account), else the one for the
 * system `locales`.
 */
export function initialBaseCurrency(
  settings: Pick<Settings, "baseCurrency" | "baseCurrencyChosen"> | undefined,
  locales: readonly string[]
): string {
  return settings?.baseCurrencyChosen
    ? settings.baseCurrency
    : baseCurrencyForLocales(locales)
}
