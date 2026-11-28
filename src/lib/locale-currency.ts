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

/**
 * The IANA time zones of each region in `REGION_CURRENCY`, with their legacy
 * aliases (from the tz database's `zone.tab` and links). Kosovo has none of
 * its own.
 */
const REGION_TIME_ZONES: Record<string, readonly string[]> = {
  AD: ["Europe/Andorra"],
  AT: ["Europe/Vienna"],
  AU: [
    "Antarctica/Macquarie",
    "Australia/ACT",
    "Australia/Adelaide",
    "Australia/Brisbane",
    "Australia/Broken_Hill",
    "Australia/Canberra",
    "Australia/Currie",
    "Australia/Darwin",
    "Australia/Eucla",
    "Australia/Hobart",
    "Australia/LHI",
    "Australia/Lindeman",
    "Australia/Lord_Howe",
    "Australia/Melbourne",
    "Australia/NSW",
    "Australia/North",
    "Australia/Perth",
    "Australia/Queensland",
    "Australia/South",
    "Australia/Sydney",
    "Australia/Tasmania",
    "Australia/Victoria",
    "Australia/West",
    "Australia/Yancowinna",
  ],
  BE: ["Europe/Brussels"],
  BR: [
    "America/Araguaina",
    "America/Bahia",
    "America/Belem",
    "America/Boa_Vista",
    "America/Campo_Grande",
    "America/Cuiaba",
    "America/Eirunepe",
    "America/Fortaleza",
    "America/Maceio",
    "America/Manaus",
    "America/Noronha",
    "America/Porto_Acre",
    "America/Porto_Velho",
    "America/Recife",
    "America/Rio_Branco",
    "America/Santarem",
    "America/Sao_Paulo",
    "Brazil/Acre",
    "Brazil/DeNoronha",
    "Brazil/East",
    "Brazil/West",
  ],
  CA: [
    "America/Atikokan",
    "America/Blanc-Sablon",
    "America/Cambridge_Bay",
    "America/Coral_Harbour",
    "America/Creston",
    "America/Dawson",
    "America/Dawson_Creek",
    "America/Edmonton",
    "America/Fort_Nelson",
    "America/Glace_Bay",
    "America/Goose_Bay",
    "America/Halifax",
    "America/Inuvik",
    "America/Iqaluit",
    "America/Moncton",
    "America/Montreal",
    "America/Nipigon",
    "America/Pangnirtung",
    "America/Rainy_River",
    "America/Rankin_Inlet",
    "America/Regina",
    "America/Resolute",
    "America/St_Johns",
    "America/Swift_Current",
    "America/Thunder_Bay",
    "America/Toronto",
    "America/Vancouver",
    "America/Whitehorse",
    "America/Winnipeg",
    "America/Yellowknife",
    "Canada/Atlantic",
    "Canada/Central",
    "Canada/Eastern",
    "Canada/Mountain",
    "Canada/Newfoundland",
    "Canada/Pacific",
    "Canada/Saskatchewan",
    "Canada/Yukon",
  ],
  CH: ["Europe/Zurich"],
  CN: [
    "Asia/Chongqing",
    "Asia/Chungking",
    "Asia/Harbin",
    "Asia/Kashgar",
    "Asia/Shanghai",
    "Asia/Urumqi",
    "PRC",
  ],
  CY: ["Asia/Famagusta", "Asia/Nicosia", "Europe/Nicosia"],
  CZ: ["Europe/Prague"],
  DE: ["Europe/Berlin", "Europe/Busingen"],
  DK: ["Europe/Copenhagen"],
  EE: ["Europe/Tallinn"],
  ES: ["Africa/Ceuta", "Atlantic/Canary", "Europe/Madrid"],
  FI: ["Europe/Helsinki"],
  FO: ["Atlantic/Faeroe", "Atlantic/Faroe"],
  FR: ["Europe/Paris"],
  GB: ["Europe/Belfast", "Europe/London", "GB", "GB-Eire"],
  GG: ["Europe/Guernsey"],
  GL: [
    "America/Danmarkshavn",
    "America/Godthab",
    "America/Nuuk",
    "America/Scoresbysund",
    "America/Thule",
  ],
  GR: ["Europe/Athens"],
  HK: ["Asia/Hong_Kong", "Hongkong"],
  HR: ["Europe/Zagreb"],
  HU: ["Europe/Budapest"],
  ID: [
    "Asia/Jakarta",
    "Asia/Jayapura",
    "Asia/Makassar",
    "Asia/Pontianak",
    "Asia/Ujung_Pandang",
  ],
  IE: ["Eire", "Europe/Dublin"],
  IL: ["Asia/Jerusalem", "Asia/Tel_Aviv", "Israel"],
  IM: ["Europe/Isle_of_Man"],
  IN: ["Asia/Calcutta", "Asia/Kolkata"],
  IS: ["Atlantic/Reykjavik", "Iceland"],
  IT: ["Europe/Rome"],
  JE: ["Europe/Jersey"],
  JP: ["Asia/Tokyo", "Japan"],
  KR: ["Asia/Seoul", "ROK"],
  LI: ["Europe/Vaduz"],
  LT: ["Europe/Vilnius"],
  LU: ["Europe/Luxembourg"],
  LV: ["Europe/Riga"],
  MC: ["Europe/Monaco"],
  ME: ["Europe/Podgorica"],
  MT: ["Europe/Malta"],
  MX: [
    "America/Bahia_Banderas",
    "America/Cancun",
    "America/Chihuahua",
    "America/Ciudad_Juarez",
    "America/Ensenada",
    "America/Hermosillo",
    "America/Matamoros",
    "America/Mazatlan",
    "America/Merida",
    "America/Mexico_City",
    "America/Monterrey",
    "America/Ojinaga",
    "America/Santa_Isabel",
    "America/Tijuana",
    "Mexico/BajaNorte",
    "Mexico/BajaSur",
    "Mexico/General",
  ],
  MY: ["Asia/Kuala_Lumpur", "Asia/Kuching"],
  NL: ["Europe/Amsterdam"],
  NO: ["Atlantic/Jan_Mayen", "Europe/Oslo"],
  NZ: ["NZ", "NZ-CHAT", "Pacific/Auckland", "Pacific/Chatham"],
  PH: ["Asia/Manila"],
  PL: ["Europe/Warsaw", "Poland"],
  PR: ["America/Puerto_Rico"],
  PT: ["Atlantic/Azores", "Atlantic/Madeira", "Europe/Lisbon", "Portugal"],
  RO: ["Europe/Bucharest"],
  SE: ["Europe/Stockholm"],
  SG: ["Asia/Singapore", "Singapore"],
  SI: ["Europe/Ljubljana"],
  SK: ["Europe/Bratislava"],
  SM: ["Europe/San_Marino"],
  TH: ["Asia/Bangkok"],
  TR: ["Asia/Istanbul", "Europe/Istanbul", "Turkey"],
  US: [
    "America/Adak",
    "America/Anchorage",
    "America/Atka",
    "America/Boise",
    "America/Chicago",
    "America/Denver",
    "America/Detroit",
    "America/Fort_Wayne",
    "America/Indiana/Indianapolis",
    "America/Indiana/Knox",
    "America/Indiana/Marengo",
    "America/Indiana/Petersburg",
    "America/Indiana/Tell_City",
    "America/Indiana/Vevay",
    "America/Indiana/Vincennes",
    "America/Indiana/Winamac",
    "America/Indianapolis",
    "America/Juneau",
    "America/Kentucky/Louisville",
    "America/Kentucky/Monticello",
    "America/Knox_IN",
    "America/Los_Angeles",
    "America/Louisville",
    "America/Menominee",
    "America/Metlakatla",
    "America/New_York",
    "America/Nome",
    "America/North_Dakota/Beulah",
    "America/North_Dakota/Center",
    "America/North_Dakota/New_Salem",
    "America/Phoenix",
    "America/Shiprock",
    "America/Sitka",
    "America/Yakutat",
    "Navajo",
    "Pacific/Honolulu",
    "Pacific/Johnston",
    "US/Alaska",
    "US/Aleutian",
    "US/Arizona",
    "US/Central",
    "US/East-Indiana",
    "US/Eastern",
    "US/Hawaii",
    "US/Indiana-Starke",
    "US/Michigan",
    "US/Mountain",
    "US/Pacific",
  ],
  VA: ["Europe/Vatican"],
  ZA: ["Africa/Johannesburg"],
}

/** The region of each time zone in `REGION_TIME_ZONES`. */
const TIME_ZONE_REGION: Record<string, string> = Object.fromEntries(
  Object.entries(REGION_TIME_ZONES).flatMap(([region, zones]) =>
    zones.map((zone) => [zone, region])
  )
)

/** The system's time zone and UI languages, e.g. from `Intl` and `navigator`. */
export interface SystemLocale {
  /** IANA time zone, e.g. `Europe/Amsterdam`. */
  timeZone?: string
  /** UI languages, e.g. `navigator.languages`. */
  locales: readonly string[]
}

/**
 * The Base Currency to preselect for the system: the currency of the time
 * zone's region (where the user lives), else of the `locales` (the UI
 * language, which often says nothing about where the user lives), else EUR.
 */
export function baseCurrencyForSystem({
  timeZone,
  locales,
}: SystemLocale): BaseCurrency {
  const currency = REGION_CURRENCY[TIME_ZONE_REGION[timeZone ?? ""] ?? ""]
  return currency ?? baseCurrencyForLocales(locales)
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
 * `system` (see `baseCurrencyForSystem`).
 */
export function initialBaseCurrency(
  settings: Pick<Settings, "baseCurrency" | "baseCurrencyChosen"> | undefined,
  system: SystemLocale
): string {
  return settings?.baseCurrencyChosen
    ? settings.baseCurrency
    : baseCurrencyForSystem(system)
}
