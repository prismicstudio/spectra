import { useEffect, useState } from "react"

import {
  BASE_CURRENCIES,
  getSettings,
  setBaseCurrency,
  setOfflineMode,
  type Settings,
} from "@/api/settings"
import { Checkbox } from "@/components/ui/checkbox"
import { SegmentedControl } from "@/components/ui/segmented-control"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import {
  SettingRow,
  SettingRows,
  SettingsSection,
} from "@/components/settings-section"
import { ErrorMessage } from "@/components/status-message"
import { type Theme, useTheme } from "@/components/theme-provider"
import { invalidate, refresh } from "@/hooks/use-market-data"

const currencyItems = BASE_CURRENCIES.map((c) => ({ label: c, value: c }))

const themeItems: { value: Theme; label: string }[] = [
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
  { value: "system", label: "System" },
]

/** Light, Dark or following the system; the `d` key toggles it too. */
function ThemeSetting() {
  const { theme, setTheme } = useTheme()
  return (
    <SettingRow
      label="Theme"
      hint="System follows your desktop. Press D anywhere to switch between light and dark."
    >
      <SegmentedControl
        items={themeItems}
        value={theme}
        onValueChange={setTheme}
        aria-label="Theme"
      />
    </SettingRow>
  )
}

/** Theme, Base Currency and Offline Mode. */
export function GeneralSettings() {
  const [settings, setSettings] = useState<Settings>()
  const [pending, setPending] = useState(false)
  const [error, setError] = useState<string>()

  useEffect(() => {
    getSettings()
      .then(setSettings)
      .catch((caught: Error) => setError(caught.message))
  }, [])

  async function run(action: () => Promise<void>) {
    setPending(true)
    setError(undefined)
    try {
      await action()
      setSettings(await getSettings())
    } catch (caught) {
      setError((caught as Error).message)
    } finally {
      setPending(false)
    }
  }

  const changeBase = (currency: string) =>
    void run(async () => {
      await setBaseCurrency(currency)
      // Every amount is revalued; fetch rates the new currency still lacks.
      invalidate()
      void refresh(true)
    })

  const changeOffline = (offline: boolean) =>
    void run(async () => {
      await setOfflineMode(offline)
      if (!offline) void refresh(false)
    })

  return (
    <SettingsSection
      title="General"
      description="How Spectra looks, the Base Currency your Portfolio is reported in, and whether Spectra may use the network."
    >
      <SettingRows>
        <ThemeSetting />
        <SettingRow
          label="Base Currency"
          hint="Holdings and Dividends are converted at ECB reference rates: costs and Dividends at the rate of their date, market values at the latest rate."
        >
          <Select
            items={currencyItems}
            value={settings?.baseCurrency ?? null}
            onValueChange={(next) => {
              if (next !== null && next !== settings?.baseCurrency)
                changeBase(next)
            }}
            disabled={pending || !settings}
          >
            <SelectTrigger className="w-28" aria-label="Base Currency">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {currencyItems.map((item) => (
                <SelectItem key={item.value} value={item.value}>
                  {item.label}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </SettingRow>
        <SettingRow
          label="Offline Mode"
          hint="Spectra contacts no service at all and works from the prices and exchange rates it already stored."
        >
          <Checkbox
            aria-label="Offline Mode"
            checked={settings?.offlineMode ?? false}
            disabled={pending || !settings}
            onCheckedChange={(checked) => changeOffline(checked)}
          />
        </SettingRow>
      </SettingRows>
      {error ? <ErrorMessage>{error}</ErrorMessage> : null}
    </SettingsSection>
  )
}

const services = [
  {
    name: "OpenFIGI",
    purpose: "Finds the exchange listings of your Instruments",
    sent: "ISINs",
  },
  {
    name: "Yahoo Finance",
    purpose: "Daily closing prices",
    sent: "Ticker with exchange suffix and a date range",
  },
  {
    name: "European Central Bank",
    purpose: "Euro foreign exchange reference rates",
    sent: "Nothing but the request for the published rates file",
  },
  {
    name: "Frankfurter",
    purpose: "The same ECB rates, when the ECB is unreachable",
    sent: "Currency codes and a date range",
  },
  {
    name: "GitHub",
    purpose:
      "Checks for a new version of Spectra on launch, unless turned off under Updates, and downloads it",
    sent: "Nothing but the request for the latest release's files",
  },
]

/** Which services Spectra contacts and what it sends them. */
export function PrivacySettings() {
  return (
    <SettingsSection
      title="Privacy and data sources"
      description="Your transactions, quantities and amounts never leave this computer. Spectra has no telemetry, no analytics and no account. Only these services are contacted, never in Offline Mode."
    >
      <dl className="flex flex-col text-[13px]">
        {services.map((s) => (
          <div
            key={s.name}
            className="grid gap-x-8 gap-y-0.5 border-b border-dashed py-2.5 first:pt-0 last:border-b-0 last:pb-0 sm:grid-cols-[200px_minmax(0,1fr)]"
          >
            <dt className="font-medium">{s.name}</dt>
            <dd className="flex flex-col gap-0.5">
              <span>{s.purpose}</span>
              <span className="text-xs text-muted-foreground">
                Sent: {s.sent}
              </span>
            </dd>
          </div>
        ))}
      </dl>
    </SettingsSection>
  )
}
