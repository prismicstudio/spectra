import { useEffect, useState, type FormEvent } from "react"
import { KeyRoundIcon, Trash2Icon } from "lucide-react"

import {
  marketSettings,
  setEodhdKey,
  setPriceProviderOrder,
  type MarketSettings,
  type PriceProviderOrder,
} from "@/api/market"
import { Button } from "@/components/ui/button"
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import { Input } from "@/components/ui/input"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { refresh } from "@/hooks/use-market-data"

const orderLabels: Record<PriceProviderOrder, string> = {
  eodhdFirst: "EODHD, then Yahoo",
  yahooFirst: "Yahoo, then EODHD",
}

/**
 * The user's own EODHD key (stored only in the local database, sent only to
 * EODHD) and which price provider is asked first.
 */
export function MarketDataCard() {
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
    <Card>
      <CardHeader>
        <CardTitle>Market data</CardTitle>
        <CardDescription>
          Prices come from Yahoo without a key. For better coverage, enter your
          own EODHD API key: it is stored only on this computer and sent only to
          EODHD.
        </CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-4">
        <form onSubmit={saveKey} className="flex flex-col gap-1">
          <span className="text-sm font-medium">EODHD API key</span>
          <div className="flex flex-wrap gap-2">
            <Input
              type="password"
              autoComplete="off"
              spellCheck={false}
              className="max-w-sm"
              value={key}
              onChange={(event) => setKey(event.target.value)}
              placeholder={
                settings?.hasEodhdKey ? "•••••••• (key set)" : "Not set"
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
                variant="outline"
                disabled={pending}
                onClick={clearKey}
              >
                <Trash2Icon />
                Remove key
              </Button>
            ) : null}
          </div>
        </form>
        {settings?.hasEodhdKey ? (
          <div className="flex flex-col gap-1">
            <span className="text-sm font-medium">Price provider order</span>
            <ToggleGroup
              value={[settings.priceOrder]}
              onValueChange={(value: string[]) =>
                value[0] && changeOrder(value[0] as PriceProviderOrder)
              }
              variant="outline"
              size="sm"
            >
              {(Object.keys(orderLabels) as PriceProviderOrder[]).map(
                (order) => (
                  <ToggleGroupItem key={order} value={order} disabled={pending}>
                    {orderLabels[order]}
                  </ToggleGroupItem>
                )
              )}
            </ToggleGroup>
            <p className="text-xs text-muted-foreground">
              The second is used when the first has no price or fails.
            </p>
          </div>
        ) : null}
        {status ? (
          <p className="text-sm text-muted-foreground">{status}</p>
        ) : null}
        {error ? <p className="text-sm text-destructive">{error}</p> : null}
      </CardContent>
    </Card>
  )
}
