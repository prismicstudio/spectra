import { useEffect, useState, type ReactNode } from "react"
import { Link, useParams, useSearchParams } from "react-router"
import { ChevronLeftIcon } from "lucide-react"

import {
  holdingDetail,
  listSectors,
  setSector,
  type HoldingDetail,
} from "@/api/holding-detail"
import { setListingOverride, type Listing } from "@/api/market"
import { formatMoney, formatPercent, signTone, type Money } from "@/api/money"
import { LoadError } from "@/components/dashboard/figures"
import { QuantityWarning } from "@/components/quantity-warning"
import { TransactionTypeChip } from "@/components/transaction-type-chip"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { Skeleton } from "@/components/ui/skeleton"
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
    <div className="flex flex-col pb-6">
      <div className="px-8 pt-4">
        <Link
          to="/holdings"
          className="-ml-1 inline-flex items-center gap-0.5 rounded-sm text-[13px] text-muted-foreground outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/60"
        >
          <ChevronLeftIcon aria-hidden className="size-4" />
          Holdings
        </Link>
      </div>
      {loadError ? (
        <LoadError
          what="this Holding"
          error={loadError}
          className="px-8 pt-4"
        />
      ) : detail === undefined ? (
        <DetailSkeleton />
      ) : (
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
      <div className="flex flex-wrap items-start justify-between gap-4 px-8 pt-3 pb-6">
        <div className="flex flex-col gap-1">
          <h2 className="text-[22px] leading-tight font-semibold tracking-tight">
            {holding.instrument.name}
            {holding.closed ? (
              <span className="ml-2 text-sm font-normal text-muted-foreground">
                (closed)
              </span>
            ) : null}
          </h2>
          <span className="text-[13px] text-muted-foreground">
            {holding.instrument.isin}
            {holding.previousIsins.length > 0
              ? ` (was ${holding.previousIsins.join(", ")})`
              : null}
            {holding.accountId === null ? " · Portfolio" : null}
          </span>
          {holding.quantityWarning ? (
            <QuantityWarning className="mt-1" />
          ) : null}
        </div>
        <SectorEditor
          key={holding.instrument.isin}
          isin={holding.instrument.isin}
          sector={detail.sector}
          onSaved={onChanged}
        />
      </div>

      <dl className="grid grid-cols-2 gap-x-8 gap-y-6 border-t px-8 py-6 md:grid-cols-3 xl:grid-cols-6">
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
          tone={signTone((valuation?.base ?? valuation)?.unrealizedPl?.amount)}
          sub={
            [
              formatPercent((valuation?.base ?? valuation)?.unrealizedPlPct),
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
          tone={signTone(holding.base?.realizedPl.amount)}
          sub={secondary(holding.trading?.realizedPl, holding.base?.realizedPl)}
        />
        <Stat
          label="Yield on Cost"
          value={formatPercent(detail.yieldOnCost?.percent) ?? "—"}
          sub={
            detail.yieldOnCost
              ? `${formatMoney(detail.yieldOnCost.trailingGross)} gross, last 12 months`
              : "Needs an open Holding and Base Currency amounts"
          }
        />
      </dl>

      <ListingCard isin={holding.instrument.isin} listings={detail.listings} />

      <Section
        title="Dividends received"
        description={
          detail.dividendTotals.length === 0
            ? "No Dividends yet."
            : detail.dividendTotals
                .map(
                  (t) =>
                    `${formatMoney(t.gross)} gross · ${formatMoney(t.withholdingTax)} tax · ${formatMoney(t.net)} net`
                )
                .join("  |  ") +
              (detail.dividendTotals.length > 0 && detail.dividendTotalsBase
                ? `  =  ${formatMoney(detail.dividendTotalsBase.net)} net in ${detail.dividendTotalsBase.net.currency}`
                : "")
        }
      >
        {detail.dividends.length > 0 ? (
          <Table className={FLUSH}>
            <TableHeader>
              <TableRow>
                <TableHead>Date</TableHead>
                <TableHead className="text-right">Gross</TableHead>
                <TableHead className="text-right">Withholding Tax</TableHead>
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
        ) : null}
      </Section>

      <Section title="Transactions">
        <Table className={FLUSH}>
          <TableHeader>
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
                  <TransactionTypeChip type={t.transactionType} />
                </TableCell>
                <TableCell className="max-w-md truncate" title={t.description}>
                  {t.description}
                </TableCell>
                <Amount value={t.amount ?? undefined} />
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </Section>
    </>
  )
}

/**
 * Lets a table run edge to edge on the sheet while its first and last
 * columns line up with the screen's side padding.
 */
const FLUSH =
  "[&_td:first-child]:pl-8 [&_td:last-child]:pr-8 [&_th:first-child]:pl-8 [&_th:last-child]:pr-8"

/** A titled part of the sheet, divided from the one above by a hairline. */
function Section({
  title,
  description,
  children,
}: {
  title: string
  description?: ReactNode
  children?: ReactNode
}) {
  return (
    <section className="flex flex-col gap-3 border-t py-6">
      <header className="flex flex-col gap-0.5 px-8">
        <h2 className="text-sm font-medium">{title}</h2>
        {description ? (
          <p className="text-[13px] text-muted-foreground">{description}</p>
        ) : null}
      </header>
      {children}
    </section>
  )
}

/** Placeholder while the Holding loads: header, figures and one section. */
function DetailSkeleton() {
  return (
    <div aria-hidden>
      <div className="flex flex-col gap-2 px-8 pt-3 pb-6">
        <Skeleton className="h-6 w-64" />
        <Skeleton className="h-3.5 w-32" />
      </div>
      <div className="grid grid-cols-2 gap-x-8 gap-y-6 border-t px-8 py-6 md:grid-cols-3 xl:grid-cols-6">
        {Array.from({ length: 6 }, (_, i) => (
          <div key={i} className="flex flex-col gap-2">
            <Skeleton className="h-3 w-20" />
            <Skeleton className="h-5 w-24" />
          </div>
        ))}
      </div>
      <div className="flex flex-col gap-3 border-t px-8 py-6">
        <Skeleton className="h-3.5 w-28" />
        <Skeleton className="h-8 w-72" />
      </div>
    </div>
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
    <Section
      title="Pricing Listing"
      description={
        listings.length === 0
          ? "Not resolved yet: refresh prices to find this Instrument's Listings."
          : "Choosing another Listing fetches its prices right away."
      }
    >
      {listings.length > 0 ? (
        <div className="flex flex-wrap items-center gap-3 px-8">
          <Select
            items={items}
            value={override ? String(override.id) : AUTOMATIC}
            disabled={market.refreshing}
            onValueChange={(next) => {
              if (next !== null) void choose(next)
            }}
          >
            <SelectTrigger
              size="sm"
              className="min-w-72 text-[13px]"
              aria-label="Listing"
            >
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
        </div>
      ) : null}
    </Section>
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
    <div className="flex min-w-0 flex-col gap-1">
      <dt className="text-[13px] text-muted-foreground">{label}</dt>
      <dd className={cn("text-lg leading-tight font-medium", toneClass)}>
        {value}
      </dd>
      {sub ? <dd className="text-xs text-muted-foreground">{sub}</dd> : null}
    </div>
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
