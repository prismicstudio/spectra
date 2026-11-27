import { useEffect, useState } from "react"

import {
  BASE_CURRENCIES,
  getSettings,
  setBaseCurrency,
  setOfflineMode,
  type Settings,
} from "@/api/settings"
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import { Checkbox } from "@/components/ui/checkbox"
import { Label } from "@/components/ui/label"
import { type Theme, useTheme } from "@/components/theme-provider"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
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
    <div className="flex flex-col gap-1">
      <span className="text-sm font-medium">Theme</span>
      <ToggleGroup
        value={[theme]}
        onValueChange={(value: string[]) =>
          value[0] && setTheme(value[0] as Theme)
        }
        variant="outline"
        size="sm"
        aria-label="Theme"
      >
        {themeItems.map((item) => (
          <ToggleGroupItem key={item.value} value={item.value}>
            {item.label}
          </ToggleGroupItem>
        ))}
      </ToggleGroup>
      <p className="text-xs text-muted-foreground">
        System follows your desktop. Press D anywhere to switch between light
        and dark.
      </p>
    </div>
  )
}

/** Theme, Base Currency and Offline Mode. */
export function GeneralCard() {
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
    <Card>
      <CardHeader>
        <CardTitle>General</CardTitle>
        <CardDescription>
          How Spectra looks, the Base Currency your Portfolio is reported in,
          and whether Spectra may use the network.
        </CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-4">
        <ThemeSetting />
        <div className="flex flex-col gap-1">
          <span className="text-sm font-medium">Base Currency</span>
          <Select
            items={currencyItems}
            value={settings?.baseCurrency ?? null}
            onValueChange={(next) => {
              if (next !== null && next !== settings?.baseCurrency)
                changeBase(next)
            }}
            disabled={pending || !settings}
          >
            <SelectTrigger className="w-32" aria-label="Base Currency">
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
          <p className="text-xs text-muted-foreground">
            Holdings and Dividends are converted at ECB reference rates: costs
            and Dividends at the rate of their date, market values at the latest
            rate.
          </p>
        </div>
        <div className="flex flex-col gap-1">
          <Label className="flex items-center gap-2 text-sm font-medium">
            <Checkbox
              checked={settings?.offlineMode ?? false}
              disabled={pending || !settings}
              onCheckedChange={(checked) => changeOffline(checked)}
            />
            Offline Mode
          </Label>
          <p className="text-xs text-muted-foreground">
            Spectra contacts no service at all and works from the prices and
            exchange rates it already stored.
          </p>
        </div>
        {error ? <p className="text-sm text-destructive">{error}</p> : null}
      </CardContent>
    </Card>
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
    name: "EODHD (only with your own key)",
    purpose: "Daily closing prices",
    sent: "Ticker and exchange, a date range and your API key",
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
]

/** Which services Spectra contacts and what it sends them. */
export function PrivacyCard() {
  return (
    <Card>
      <CardHeader>
        <CardTitle>Privacy &amp; data sources</CardTitle>
        <CardDescription>
          Your transactions, quantities and amounts never leave this computer.
          Spectra has no telemetry, no analytics and no account. Only these
          services are contacted, never in Offline Mode:
        </CardDescription>
      </CardHeader>
      <CardContent>
        <ul className="divide-y rounded-lg border text-sm">
          {services.map((s) => (
            <li key={s.name} className="flex flex-col gap-0.5 px-3 py-2">
              <span className="font-medium">{s.name}</span>
              <span className="text-muted-foreground">{s.purpose}</span>
              <span className="text-xs text-muted-foreground">
                Sent: {s.sent}
              </span>
            </li>
          ))}
        </ul>
      </CardContent>
    </Card>
  )
}
