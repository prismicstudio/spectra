import { useEffect, useState, type FormEvent } from "react"
import { KeyRoundIcon, Trash2Icon } from "lucide-react"

import {
  marketSettings,
  setEodhdKey,
  setPriceProviderOrder,
  type MarketSettings,
  type PriceProviderOrder,
} from "@/api/market"
import {
  SettingRow,
  SettingRows,
  SettingsSection,
} from "@/components/settings-section"
import { ErrorMessage } from "@/components/status-message"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { SegmentedControl } from "@/components/ui/segmented-control"
import { refresh } from "@/hooks/use-market-data"

const orderLabels: Record<PriceProviderOrder, string> = {
  eodhdFirst: "EODHD, then Yahoo",
  yahooFirst: "Yahoo, then EODHD",
}

const orderItems = (Object.keys(orderLabels) as PriceProviderOrder[]).map(
  (value) => ({ value, label: orderLabels[value] })
)

/**
 * The user's own EODHD key (stored only in the local database, sent only to
 * EODHD) and which price provider is asked first.
 */
export function MarketDataSettings() {
  const [settings, setSettings] = useState<MarketSettings>()
  const [key, setKey] = useState("")
  const [pending, setPending] = useState(false)
  const [error, setError] = useState<string>()
  const [status, setStatus] = useState<string>()

  useEffect(() => {
    marketSettings()
      .then(setSettings)
      .catch((caught: Error) => setError(caught.message))
  }, [])

  async function run(action: () => Promise<string>) {
    setPending(true)
    setError(undefined)
    setStatus(undefined)
    try {
      setStatus(await action())
      setSettings(await marketSettings())
    } catch (caught) {
      setError((caught as Error).message)
    } finally {
      setPending(false)
    }
  }

  const saveKey = (event: FormEvent) => {
    event.preventDefault()
    void run(async () => {
      await setEodhdKey(key)
      setKey("")
      void refresh(true)
      return "Key saved. Refreshing prices…"
    })
  }

  const clearKey = () =>
    void run(async () => {
      await setEodhdKey(null)
      return "Key removed. EODHD is no longer used."
    })

  const changeOrder = (order: PriceProviderOrder) =>
    void run(async () => {
      await setPriceProviderOrder(order)
      return `Prices now come from ${orderLabels[order]}.`
    })

  return (
    <SettingsSection
      title="Market data"
      description="Prices come from Yahoo without a key. For better coverage, enter your own EODHD API key: it is stored only on this computer and sent only to EODHD."
    >
      <SettingRows>
        <SettingRow
          label="EODHD API key"
          hint={
            settings?.hasEodhdKey
              ? "A key is set. Enter a new one to replace it."
              : "Not set: prices come from Yahoo only."
          }
        >
          <form onSubmit={saveKey} className="flex flex-wrap gap-2">
            <Input
              type="password"
              autoComplete="off"
              spellCheck={false}
              className="w-56"
              value={key}
              onChange={(event) => setKey(event.target.value)}
              placeholder={
                settings?.hasEodhdKey ? "•••••••• (key set)" : "Paste your key"
              }
              aria-label="EODHD API key"
            />
            <Button type="submit" disabled={pending || !key.trim()}>
              <KeyRoundIcon />
              {settings?.hasEodhdKey ? "Replace key" : "Save key"}
            </Button>
            {settings?.hasEodhdKey ? (
              <Button
                type="button"
                variant="ghost"
                disabled={pending}
                onClick={clearKey}
              >
                <Trash2Icon />
                Remove
              </Button>
            ) : null}
          </form>
        </SettingRow>
        {settings?.hasEodhdKey ? (
          <SettingRow
            label="Price provider order"
            hint="The second is used when the first has no price or fails."
          >
            <SegmentedControl
              items={orderItems}
              value={settings.priceOrder}
              onValueChange={(order) => {
                if (!pending && order !== settings.priceOrder)
                  changeOrder(order)
              }}
              aria-label="Price provider order"
            />
          </SettingRow>
        ) : null}
      </SettingRows>
      {status ? (
        <p role="status" className="text-[13px] text-muted-foreground">
          {status}
        </p>
      ) : null}
      {error ? <ErrorMessage>{error}</ErrorMessage> : null}
    </SettingsSection>
  )
}
