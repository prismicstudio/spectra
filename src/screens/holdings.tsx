import { useEffect, useMemo, useState } from "react"
import { Link } from "react-router"
import { RefreshCwIcon, TriangleAlertIcon } from "lucide-react"

import type { Account } from "@/api/accounts"
import { listHoldings, type Holding } from "@/api/holdings"
import type { Valuation } from "@/api/market"
import { formatMoney, type Money } from "@/api/money"
import { RequiresImports } from "@/components/requires-imports"
import { SortableHead, useSorted } from "@/components/sortable-head"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Checkbox } from "@/components/ui/checkbox"
import { Label } from "@/components/ui/label"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import {
  Table,
  TableBody,
  TableCell,
  TableHeader,
  TableRow,
} from "@/components/ui/table"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { useAccounts } from "@/hooks/use-accounts"
import { refresh, useMarketData } from "@/hooks/use-market-data"
import { cn } from "@/lib/utils"

export function HoldingsScreen() {
  return (
    <RequiresImports>
      <HoldingsView />
    </RequiresImports>
  )
}

const PORTFOLIO = "portfolio"

/** Amounts in the Base Currency (default) or each Instrument's trading currency. */
type CurrencyView = "base" | "trading"

/** The cost and valuation figures shown for a Holding in `view`. */
function figures(holding: Holding, view: CurrencyView) {
  const cost = view === "base" ? holding.base : holding.trading
  const v = holding.valuation
  const value = view === "base" ? v?.base : v
  return {
    cost,
    marketValue: value?.marketValue,
    unrealizedPl: value?.unrealizedPl ?? undefined,
    unrealizedPlPct: value?.unrealizedPlPct,
  }
}

function HoldingsView() {
  const { accounts } = useAccounts()
  const [scope, setScope] = useState<number | typeof PORTFOLIO>(PORTFOLIO)
  const [includeClosed, setIncludeClosed] = useState(false)
  const [view, setView] = useState<CurrencyView>("base")
  const [holdings, setHoldings] = useState<Holding[]>()
  const [loadError, setLoadError] = useState<Error>()
  const market = useMarketData()

  useEffect(() => {
    let cancelled = false
    listHoldings({
      account: scope === PORTFOLIO ? undefined : scope,
      includeClosed,
    }).then(
      (loaded) => {
        if (cancelled) return
        setHoldings(loaded)
        setLoadError(undefined)
      },
      (error: Error) => !cancelled && setLoadError(error)
    )
    return () => {
      cancelled = true
    }
  }, [scope, includeClosed, market.version])

  // Each row with the figures of the current view, so sorting follows it.
  const rows = useMemo(
    () => holdings?.map((h) => ({ ...h, shown: figures(h, view) })),
    [holdings, view]
  )
  const { sorted, sort, toggle } = useSorted(
    rows,
    {
      instrument: (h) => h.instrument.name.toLowerCase(),
      quantity: (h) => Number(h.quantity),
      averageCost: (h) => amount(h.shown.cost?.averageCost),
      costValue: (h) => amount(h.shown.cost?.costValue),
      realizedPl: (h) => amount(h.shown.cost?.realizedPl),
      price: (h) => amount(h.valuation?.price.close),
      marketValue: (h) => amount(h.shown.marketValue),
      unrealizedPl: (h) => amount(h.shown.unrealizedPl),
      weight: (h) => numeric(h.valuation?.weight),
    },
    { key: "instrument", direction: "asc" }
  )

  return (
    <div className="flex flex-col gap-4 p-4 lg:p-6">
      <div className="flex flex-wrap items-center gap-4">
        <ScopeSelect accounts={accounts} value={scope} onChange={setScope} />
        <Label className="flex items-center gap-2 text-sm font-normal">
          <Checkbox
            checked={includeClosed}
            onCheckedChange={(checked) => setIncludeClosed(checked)}
          />
          Show closed positions
        </Label>
        <ToggleGroup
          value={[view]}
          onValueChange={(value: string[]) =>
            value[0] && setView(value[0] as CurrencyView)
          }
          variant="outline"
          size="sm"
          aria-label="Currency"
        >
          <ToggleGroupItem value="base">Base Currency</ToggleGroupItem>
          <ToggleGroupItem value="trading">Trading currency</ToggleGroupItem>
        </ToggleGroup>
        <div className="ml-auto flex items-center gap-3">
          <MarketStatus />
          <Button
            variant="outline"
            size="sm"
            disabled={market.refreshing}
            onClick={() => void refresh(true)}
          >
            <RefreshCwIcon
              className={cn(market.refreshing && "animate-spin")}
            />
            {market.refreshing ? "Refreshing…" : "Refresh prices"}
          </Button>
        </div>
      </div>
      {loadError ? (
        <p className="text-sm text-destructive">
          Could not load Holdings: {loadError.message}
        </p>
      ) : sorted === undefined ? null : (
        <div className="overflow-x-auto rounded-lg border">
          <Table>
            <TableHeader className="bg-muted">
              <TableRow>
                <SortableHead column="instrument" sort={sort} onSort={toggle}>
                  Instrument
                </SortableHead>
                <SortableHead
                  column="quantity"
                  sort={sort}
                  onSort={toggle}
                  className="text-right"
                >
                  Quantity
                </SortableHead>
                <SortableHead
                  column="averageCost"
                  sort={sort}
                  onSort={toggle}
                  className="text-right"
                >
                  Average Cost
                </SortableHead>
                <SortableHead
                  column="costValue"
                  sort={sort}
                  onSort={toggle}
                  className="text-right"
                >
                  Cost value
                </SortableHead>
                <SortableHead
                  column="price"
                  sort={sort}
                  onSort={toggle}
                  className="text-right"
                >
                  Price
                </SortableHead>
                <SortableHead
                  column="marketValue"
                  sort={sort}
                  onSort={toggle}
                  className="text-right"
                >
                  Market value
                </SortableHead>
                <SortableHead
                  column="unrealizedPl"
                  sort={sort}
                  onSort={toggle}
                  className="text-right"
                >
                  Unrealized P/L
                </SortableHead>
                <SortableHead
                  column="weight"
                  sort={sort}
                  onSort={toggle}
                  className="text-right"
                >
                  Weight
                </SortableHead>
                <SortableHead
                  column="realizedPl"
                  sort={sort}
                  onSort={toggle}
                  className="text-right"
                >
                  Realized P/L
                </SortableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {sorted.length === 0 ? (
                <TableRow>
                  <TableCell
                    colSpan={9}
                    className="py-8 text-center text-muted-foreground"
                  >
                    No open positions.
                  </TableCell>
                </TableRow>
              ) : (
                sorted.map((holding) => (
                  <HoldingRow
                    key={`${holding.accountId ?? PORTFOLIO}-${holding.instrument.isin}`}
                    holding={holding}
                    shown={holding.shown}
                  />
                ))
              )}
            </TableBody>
          </Table>
        </div>
      )}
    </div>
  )
}

function HoldingRow({
  holding,
  shown,
}: {
  holding: Holding
  shown: ReturnType<typeof figures>
}) {
  const { cost, marketValue, unrealizedPl, unrealizedPlPct } = shown
  return (
    <TableRow className={cn(holding.closed && "text-muted-foreground")}>
      <TableCell>
        <div className="flex flex-col">
          <span>
            <Link
              to={detailHref(holding)}
              className="font-medium underline-offset-4 hover:underline"
            >
              {holding.instrument.name}
            </Link>
            {holding.closed ? (
              <span className="ml-2 text-xs">(closed)</span>
            ) : null}
          </span>
          <span className="text-xs text-muted-foreground">
            {holding.instrument.isin}
            {holding.previousIsins.length > 0
              ? ` (was ${holding.previousIsins.join(", ")})`
              : null}
          </span>
          {holding.quantityWarning ? (
            <Badge
              variant="destructive"
              className="mt-1"
              render={
                <Link
                  to="/transactions"
                  title="An unclassified row concerns this Instrument. Review it under Transactions."
                />
              }
            >
              <TriangleAlertIcon />
              Quantities may be wrong
            </Badge>
          ) : null}
        </div>
      </TableCell>
      <TableCell className="text-right tabular-nums">
        {holding.quantity}
      </TableCell>
      <MoneyCell value={cost?.averageCost} />
      <MoneyCell value={cost?.costValue} />
      <PriceCell valuation={holding.valuation} />
      <MoneyCell value={marketValue} />
      <MoneyCell
        value={unrealizedPl}
        secondaryText={percent(unrealizedPlPct)}
        signed
      />
      <TableCell className="text-right tabular-nums">
        {percent(holding.valuation?.weight) ?? "—"}
      </TableCell>
      <MoneyCell value={cost?.realizedPl} signed />
    </TableRow>
  )
}

function MoneyCell({
  value,
  secondary,
  secondaryText,
  signed = false,
}: {
  value?: Money
  secondary?: Money
  secondaryText?: string
  signed?: boolean
}) {
  const tone =
    signed && value
      ? value.amount.startsWith("-")
        ? "text-destructive"
        : Number(value.amount) > 0
          ? "text-emerald-600 dark:text-emerald-400"
          : ""
      : ""
  return (
    <TableCell className="text-right tabular-nums">
      <div className="flex flex-col">
        <span className={tone}>{value ? formatMoney(value) : "—"}</span>
        {secondary || secondaryText ? (
          <span className="text-xs text-muted-foreground">
            {secondary ? formatMoney(secondary) : secondaryText}
          </span>
        ) : null}
      </div>
    </TableCell>
  )
}

function ScopeSelect({
  accounts,
  value,
  onChange,
}: {
  accounts?: Account[]
  value: number | typeof PORTFOLIO
  onChange: (value: number | typeof PORTFOLIO) => void
}) {
  const items = [
    { label: "Portfolio (all Accounts)", value: PORTFOLIO },
    ...(accounts ?? []).map((a) => ({ label: a.name, value: String(a.id) })),
  ]
  return (
    <Select
      items={items}
      value={String(value)}
      onValueChange={(next) => {
        if (next !== null)
          onChange(next === PORTFOLIO ? PORTFOLIO : Number(next))
      }}
    >
      <SelectTrigger className="min-w-48" aria-label="Account">
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {items.map((item) => (
          <SelectItem key={item.value} value={item.value}>
            {item.label}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  )
}

/** The Holding detail page of this row (Account or Portfolio). */
function detailHref(holding: Holding) {
  const isin = encodeURIComponent(holding.instrument.isin)
  return holding.accountId === null
    ? `/holdings/${isin}`
    : `/holdings/${isin}?account=${holding.accountId}`
}

function amount(money?: Money) {
  return money ? Number(money.amount) : undefined
}

function numeric(value?: string | null) {
  return value == null ? undefined : Number(value)
}

function percent(value?: string | null) {
  return value == null ? undefined : `${value}%`
}

const updatedFormat = new Intl.DateTimeFormat(undefined, {
  dateStyle: "medium",
  timeStyle: "short",
})

/** Latest close of the chosen Listing, with "updated · source". */
function PriceCell({ valuation }: { valuation?: Valuation | null }) {
  if (!valuation) {
    return <TableCell className="text-right text-muted-foreground">—</TableCell>
  }
  const { price } = valuation
  const updated = updatedFormat.format(new Date(price.fetchedAt))
  return (
    <TableCell className="text-right tabular-nums">
      <div
        className="flex flex-col"
        title={`Close of ${price.date} on ${valuation.ticker} (${valuation.exchange})`}
      >
        <span className="inline-flex items-center justify-end gap-1">
          {price.stale ? (
            <TriangleAlertIcon
              className="size-3.5 text-amber-500"
              aria-label="Stale price"
            >
              <title>
                The last refresh could not update this price; showing the last
                known close.
              </title>
            </TriangleAlertIcon>
          ) : null}
          {formatMoney(price.close)}
        </span>
        <span className="text-xs text-muted-foreground">
          {updated} · {price.source}
        </span>
      </div>
    </TableCell>
  )
}

/** Outcome of the latest market-data refresh. */
function MarketStatus() {
  const { report, error } = useMarketData()
  if (error) {
    return (
      <span className="text-xs text-destructive">
        Refresh failed: {error.message}
      </span>
    )
  }
  if (!report) return null
  if (report.offline) {
    return (
      <span className="text-xs text-muted-foreground">
        Offline Mode: showing stored prices and rates
      </span>
    )
  }
  const rejected = report.disabledSources
  if (rejected.length > 0) {
    return (
      <span className="inline-flex items-center gap-1 text-xs text-amber-600 dark:text-amber-400">
        <TriangleAlertIcon className="size-3.5" />
        {rejected.join(", ")} rejected your API key and is off for this session;
        using the fallback. Check the key in Settings.
      </span>
    )
  }
  if (report.failures.length === 0) return null
  return (
    <span
      className="inline-flex items-center gap-1 text-xs text-amber-600 dark:text-amber-400"
      title={report.failures
        .map((f) => `${f.subject} — ${f.message}`)
        .join("\n")}
    >
      <TriangleAlertIcon className="size-3.5" />
      {report.failures.length} could not be updated; showing last known prices
    </span>
  )
}
