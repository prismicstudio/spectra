import { useEffect, useState, type ReactNode } from "react"
import { Link, useParams, useSearchParams } from "react-router"
import { ArrowLeftIcon, TriangleAlertIcon } from "lucide-react"

import {
  holdingDetail,
  listSectors,
  setSector,
  type HoldingDetail,
} from "@/api/holding-detail"
import { setListingOverride, type Listing } from "@/api/market"
import { formatMoney, type Money } from "@/api/money"
import { transactionTypeLabels } from "@/api/transactions"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import { Input } from "@/components/ui/input"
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
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table"
import { track, useMarketData } from "@/hooks/use-market-data"
import { cn } from "@/lib/utils"

/** `/holdings/:isin`, optionally `?account=<id>`; Portfolio without it. */
export function HoldingDetailScreen() {
  const { isin = "" } = useParams()
  const [search] = useSearchParams()
  const accountParam = search.get("account")
  const account = accountParam ? Number(accountParam) : undefined
  const [detail, setDetail] = useState<HoldingDetail>()
  const [loadError, setLoadError] = useState<Error>()
  const [reload, setReload] = useState(0)
  const market = useMarketData()

  useEffect(() => {
    let cancelled = false
    holdingDetail(isin, account).then(
      (loaded) => {
        if (cancelled) return
        setDetail(loaded)
        setLoadError(undefined)
      },
      (error: Error) => !cancelled && setLoadError(error)
    )
    return () => {
      cancelled = true
    }
  }, [isin, account, market.version, reload])

  return (
    <div className="flex flex-col gap-4 p-4 lg:p-6">
      <div>
        <Button variant="ghost" size="sm" render={<Link to="/holdings" />}>
          <ArrowLeftIcon />
          Holdings
        </Button>
      </div>
      {loadError ? (
        <p className="text-sm text-destructive">
          Could not load this Holding: {loadError.message}
        </p>
      ) : detail === undefined ? null : (
        <DetailView detail={detail} onChanged={() => setReload((n) => n + 1)} />
      )}
    </div>
  )
}

function DetailView({
  detail,
  onChanged,
}: {
  detail: HoldingDetail
  onChanged: () => void
}) {
  const { holding } = detail
  const valuation = holding.valuation
  return (
    <>
      <div className="flex flex-wrap items-start justify-between gap-4">
        <div className="flex flex-col gap-1">
          <h2 className="text-xl font-semibold">
            {holding.instrument.name}
            {holding.closed ? (
              <span className="ml-2 text-sm font-normal text-muted-foreground">
                (closed)
              </span>
            ) : null}
          </h2>
          <span className="text-sm text-muted-foreground">
            {holding.instrument.isin}
            {holding.previousIsins.length > 0
              ? ` (was ${holding.previousIsins.join(", ")})`
              : null}
            {holding.accountId === null ? " · Portfolio" : null}
          </span>
          {holding.quantityWarning ? (
            <Badge
              variant="destructive"
              className="mt-1 w-fit"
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
        <SectorEditor
          key={holding.instrument.isin}
          isin={holding.instrument.isin}
          sector={detail.sector}
          onSaved={onChanged}
        />
      </div>

      <div className="grid grid-cols-2 gap-4 md:grid-cols-3 xl:grid-cols-6">
        <Stat label="Quantity" value={holding.quantity} />
        <Stat
          label="Average Cost"
          value={money(holding.base?.averageCost)}
          sub={secondary(
            holding.trading?.averageCost,
            holding.base?.averageCost
          )}
        />
        <Stat
          label="Market value"
          value={money(valuation?.base?.marketValue ?? valuation?.marketValue)}
          sub={
            valuation
              ? `${valuation.base && valuation.base.marketValue.currency !== valuation.marketValue.currency ? `${formatMoney(valuation.marketValue)} · ` : ""}${formatMoney(valuation.price.close)} on ${valuation.price.date}${valuation.price.stale ? " (stale)" : ""} · ${valuation.ticker}`
              : undefined
          }
        />
        <Stat
          label="Unrealized P/L"
          value={money(
            (valuation?.base ?? valuation)?.unrealizedPl ?? undefined
          )}
          tone={tone((valuation?.base ?? valuation)?.unrealizedPl ?? undefined)}
          sub={
            [
              percent((valuation?.base ?? valuation)?.unrealizedPlPct),
              valuation?.base
                ? secondary(
                    valuation.unrealizedPl ?? undefined,
                    valuation.base.unrealizedPl ?? undefined
                  )
                : undefined,
            ]
              .filter(Boolean)
              .join(" · ") || undefined
          }
        />
        <Stat
          label="Realized P/L"
          value={money(holding.base?.realizedPl)}
          tone={tone(holding.base?.realizedPl)}
          sub={secondary(holding.trading?.realizedPl, holding.base?.realizedPl)}
        />
        <Stat
          label="Yield on Cost"
          value={percent(detail.yieldOnCost?.percent) ?? "—"}
          sub={
            detail.yieldOnCost
              ? `${formatMoney(detail.yieldOnCost.trailingGross)} gross, last 12 months`
              : "Needs an open position and Base Currency amounts"
          }
        />
      </div>

      <ListingCard isin={holding.instrument.isin} listings={detail.listings} />

      <Card>
        <CardHeader>
          <CardTitle>Dividends received</CardTitle>
          <CardDescription>
            {detail.dividendTotals.length === 0
              ? "No Dividends yet."
              : detail.dividendTotals
                  .map(
                    (t) =>
                      `${formatMoney(t.gross)} gross · ${formatMoney(t.withholdingTax)} tax · ${formatMoney(t.net)} net`
                  )
                  .join("  |  ") +
                (detail.dividendTotals.length > 0 && detail.dividendTotalsBase
                  ? `  =  ${formatMoney(detail.dividendTotalsBase.net)} net in ${detail.dividendTotalsBase.net.currency}`
                  : "")}
          </CardDescription>
        </CardHeader>
        {detail.dividends.length > 0 ? (
          <CardContent>
            <div className="overflow-x-auto rounded-lg border">
              <Table>
                <TableHeader className="bg-muted">
                  <TableRow>
                    <TableHead>Date</TableHead>
                    <TableHead className="text-right">Gross</TableHead>
                    <TableHead className="text-right">
                      Withholding Tax
                    </TableHead>
                    <TableHead className="text-right">Net</TableHead>
                    <TableHead className="text-right">Settled</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {detail.dividends.map((d, i) => (
                    <TableRow key={`${d.accountId}-${d.date}-${i}`}>
                      <TableCell className="tabular-nums">{d.date}</TableCell>
                      <Amount value={d.gross} />
                      <Amount value={d.withholdingTax} />
                      <Amount value={d.net} />
                      <Amount value={d.settled ?? undefined} />
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
            </div>
          </CardContent>
        ) : null}
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>Transactions</CardTitle>
        </CardHeader>
        <CardContent>
          <div className="overflow-x-auto rounded-lg border">
            <Table>
              <TableHeader className="bg-muted">
                <TableRow>
                  <TableHead>Date</TableHead>
                  <TableHead>Type</TableHead>
                  <TableHead>Description</TableHead>
                  <TableHead className="text-right">Amount</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {detail.transactions.map((t) => (
                  <TableRow key={t.id}>
                    <TableCell className="tabular-nums">{t.date}</TableCell>
                    <TableCell>
                      <Badge
                        variant={
                          t.transactionType === "unclassified"
                            ? "destructive"
                            : "outline"
                        }
                      >
                        {transactionTypeLabels[t.transactionType]}
                      </Badge>
                    </TableCell>
                    <TableCell
                      className="max-w-md truncate"
                      title={t.description}
                    >
                      {t.description}
                    </TableCell>
                    <Amount value={t.amount ?? undefined} />
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </div>
        </CardContent>
      </Card>
    </>
  )
}

const AUTOMATIC = "automatic"

/** The Listing used for pricing; the user may override the automatic choice. */
function ListingCard({
  isin,
  listings,
}: {
  isin: string
  listings: Listing[]
}) {
  const market = useMarketData()
  const [error, setError] = useState<Error>()
  const override = listings.find((l) => l.overridden)
  const chosen = listings.find((l) => l.chosen)
  const items = [
    {
      label: `Automatic${!override && chosen ? ` (${describe(chosen)})` : ""}`,
      value: AUTOMATIC,
    },
    ...listings.map((l) => ({ label: describe(l), value: String(l.id) })),
  ]

  async function choose(value: string) {
    setError(undefined)
    try {
      await track(() =>
        setListingOverride(isin, value === AUTOMATIC ? null : Number(value))
      )
    } catch (e) {
      setError(e as Error)
    }
  }

  return (
    <Card>
      <CardHeader>
        <CardTitle>Pricing Listing</CardTitle>
        <CardDescription>
          {listings.length === 0
            ? "Not resolved yet: refresh prices to find this Instrument's Listings."
            : "Choosing another Listing fetches its prices right away."}
        </CardDescription>
      </CardHeader>
      {listings.length > 0 ? (
        <CardContent className="flex flex-wrap items-center gap-3">
          <Select
            items={items}
            value={override ? String(override.id) : AUTOMATIC}
            disabled={market.refreshing}
            onValueChange={(next) => {
              if (next !== null) void choose(next)
            }}
          >
            <SelectTrigger className="min-w-72" aria-label="Listing">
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
          {market.refreshing ? (
            <span className="text-xs text-muted-foreground">
              Fetching prices…
            </span>
          ) : null}
          {error ? (
            <span className="text-xs text-destructive">{error.message}</span>
          ) : null}
        </CardContent>
      ) : null}
    </Card>
  )
}

function describe(listing: Listing) {
  return `${listing.ticker} · ${listing.exchange}${listing.currency ? ` · ${listing.currency}` : ""}`
}

/** Free-text sector tag with suggestions from the tags already in use. */
function SectorEditor({
  isin,
  sector,
  onSaved,
}: {
  isin: string
  sector: string | null
  onSaved: () => void
}) {
  const [value, setValue] = useState(sector ?? "")
  const [suggestions, setSuggestions] = useState<string[]>([])
  const [error, setError] = useState<Error>()
  const listId = `sectors-${isin}`

  useEffect(() => {
    listSectors().then(setSuggestions, () => setSuggestions([]))
  }, [sector])

  const dirty = value.trim() !== (sector ?? "")

  async function save() {
    setError(undefined)
    try {
      await setSector(isin, value.trim() === "" ? null : value)
      onSaved()
    } catch (e) {
      setError(e as Error)
    }
  }

  return (
    <form
      className="flex flex-col gap-1"
      onSubmit={(event) => {
        event.preventDefault()
        void save()
      }}
    >
      <label
        htmlFor={`${listId}-input`}
        className="text-xs text-muted-foreground"
      >
        Sector
      </label>
      <div className="flex items-center gap-2">
        <Input
          id={`${listId}-input`}
          list={listId}
          value={value}
          placeholder="e.g. Technology"
          className="w-48"
          onChange={(event) => setValue(event.target.value)}
        />
        <datalist id={listId}>
          {suggestions.map((s) => (
            <option key={s} value={s} />
          ))}
        </datalist>
        <Button type="submit" size="sm" variant="outline" disabled={!dirty}>
          Save
        </Button>
      </div>
      {error ? (
        <span className="text-xs text-destructive">{error.message}</span>
      ) : null}
    </form>
  )
}

function Stat({
  label,
  value,
  sub,
  tone: toneClass,
}: {
  label: string
  value: ReactNode
  sub?: string
  tone?: string
}) {
  return (
    <Card size="sm">
      <CardHeader>
        <CardDescription>{label}</CardDescription>
        <CardTitle className={cn("text-lg tabular-nums", toneClass)}>
          {value}
        </CardTitle>
        {sub ? (
          <span className="text-xs text-muted-foreground">{sub}</span>
        ) : null}
      </CardHeader>
    </Card>
  )
}

function Amount({ value }: { value?: Money }) {
  return (
    <TableCell className="text-right tabular-nums">
      {value ? formatMoney(value) : "—"}
    </TableCell>
  )
}

function money(value?: Money) {
  return value ? formatMoney(value) : "—"
}

/** The trading-currency figure when it differs from the Base Currency one. */
function secondary(trading?: Money, base?: Money) {
  return trading && base && trading.currency !== base.currency
    ? formatMoney(trading)
    : undefined
}

function tone(value?: Money) {
  if (!value) return ""
  if (value.amount.startsWith("-")) return "text-destructive"
  return Number(value.amount) > 0
    ? "text-emerald-600 dark:text-emerald-400"
    : ""
}

function percent(value?: string | null) {
  return value == null ? undefined : `${value}%`
}
