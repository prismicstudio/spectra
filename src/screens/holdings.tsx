import { TriangleAlertIcon } from "lucide-react"
import { useEffect, useState } from "react"
import { Link } from "react-router"

import type { Account } from "@/api/accounts"
import { listHoldings, type Holding } from "@/api/holdings"
import { formatMoney, type Money } from "@/api/money"
import { RequiresImports } from "@/components/requires-imports"
import { SortableHead, useSorted } from "@/components/sortable-head"
import { Badge } from "@/components/ui/badge"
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
import { useAccounts } from "@/hooks/use-accounts"
import { cn } from "@/lib/utils"

export function HoldingsScreen() {
  return (
    <RequiresImports>
      <HoldingsView />
    </RequiresImports>
  )
}

const PORTFOLIO = "portfolio"

function HoldingsView() {
  const { accounts } = useAccounts()
  const [scope, setScope] = useState<number | typeof PORTFOLIO>(PORTFOLIO)
  const [includeClosed, setIncludeClosed] = useState(false)
  const [holdings, setHoldings] = useState<Holding[]>()
  const [loadError, setLoadError] = useState<Error>()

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
  }, [scope, includeClosed])

  const { sorted, sort, toggle } = useSorted(
    holdings,
    {
      instrument: (h) => h.instrument.name.toLowerCase(),
      quantity: (h) => Number(h.quantity),
      averageCost: (h) => amount(h.base?.averageCost),
      costValue: (h) => amount(h.base?.costValue),
      realizedPl: (h) => amount(h.base?.realizedPl),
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
                    colSpan={5}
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

function HoldingRow({ holding }: { holding: Holding }) {
  const { base, trading } = holding
  const showTrading =
    trading &&
    base &&
    trading.averageCost.currency !== base.averageCost.currency
  return (
    <TableRow className={cn(holding.closed && "text-muted-foreground")}>
      <TableCell>
        <div className="flex flex-col">
          <span>
            {holding.instrument.name}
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
      <MoneyCell
        value={base?.averageCost}
        secondary={showTrading ? trading.averageCost : undefined}
      />
      <MoneyCell
        value={base?.costValue}
        secondary={showTrading ? trading.costValue : undefined}
      />
      <MoneyCell
        value={base?.realizedPl}
        secondary={showTrading ? trading.realizedPl : undefined}
        signed
      />
    </TableRow>
  )
}

function MoneyCell({
  value,
  secondary,
  signed = false,
}: {
  value?: Money
  secondary?: Money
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
        {secondary ? (
          <span className="text-xs text-muted-foreground">
            {formatMoney(secondary)}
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

function amount(money?: Money) {
  return money ? Number(money.amount) : undefined
}
