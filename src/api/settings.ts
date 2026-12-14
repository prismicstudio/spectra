import { z } from "zod"

import { command } from "@/lib/ipc"

/** Mirrors `spectra_core::Settings`. */
export const SettingsSchema = z.object({
  baseCurrency: z.string(),
  /** Whether the user chose the Base Currency, rather than it defaulting. */
  baseCurrencyChosen: z.boolean(),
  offlineMode: z.boolean(),
  /** Whether Spectra checks for a new version on launch. */
  updateChecks: z.boolean(),
})

export type Settings = z.infer<typeof SettingsSchema>

/** Mirrors `Settings::BASE_CURRENCIES`: currencies with ECB reference rates. */
export const BASE_CURRENCIES = [
  "EUR",
  "AUD",
  "BRL",
  "CAD",
  "CHF",
  "CNY",
  "CZK",
  "DKK",
  "GBP",
  "HKD",
  "HUF",
  "IDR",
  "ILS",
  "INR",
  "ISK",
  "JPY",
  "KRW",
  "MXN",
  "MYR",
  "NOK",
  "NZD",
  "PHP",
  "PLN",
  "RON",
  "SEK",
  "SGD",
  "THB",
  "TRY",
  "USD",
  "ZAR",
] as const

export function getSettings() {
  return command("settings", SettingsSchema)
}

export function setBaseCurrency(currency: string) {
  return command("set_base_currency", z.null(), { currency })
}

/** Under Offline Mode the core contacts no service at all. */
export function setOfflineMode(offline: boolean) {
  return command("set_offline_mode", z.null(), { offline })
}

/** Turns the update check on launch on or off; never under Offline Mode. */
export function setUpdateChecks(enabled: boolean) {
  return command("set_update_checks", z.null(), { enabled })
}
