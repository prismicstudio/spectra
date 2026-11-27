import { useEffect, useMemo, useState, type ReactNode } from "react"

import {
  clearOverride,
  rawRows,
  reviewList,
  setOverride,
  type RawRow,
} from "@/api/overrides"
import {
  amountLabel,
  listTransactions,
  TransactionTypeSchema,
  transactionTypeLabels,
  type Transaction,
  type TransactionQuery,
  type TransactionType,
} from "@/api/transactions"
import { RawRowsTable } from "@/components/raw-rows-table"
import { RequiresImports } from "@/components/requires-imports"
import { SortableHead, useSorted } from "@/components/sortable-head"
import { TransactionTypeChip } from "@/components/transaction-type-chip"
import { TypePicker, type OverrideType } from "@/components/type-picker"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import {
  Sheet,
  SheetContent,
  SheetDescription,
  SheetHeader,
  SheetTitle,
} from "@/components/ui/sheet"
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table"
import { useAccounts } from "@/hooks/use-accounts"

export function TransactionsScreen() {
  return (
    <RequiresImports>
      <TransactionsLedger />
    </RequiresImports>
  )
}

const ALL = "all"

interface Filters {
  from: string
  to: string
  type: TransactionType | typeof ALL
  isin: string
  account: string
}

const NO_FILTERS: Filters = {
  from: "",
  to: "",
  type: ALL,
  isin: ALL,
  account: ALL,
}

function toQuery(filters: Filters): TransactionQuery {
  return {
    from: filters.from || undefined,
    to: filters.to || undefined,
    types: filters.type === ALL ? undefined : [filters.type],
    isin: filters.isin === ALL ? undefined : filters.isin,
    account: filters.account === ALL ? undefined : Number(filters.account),
  }
}

function TransactionsLedger() {
  const { accounts } = useAccounts()
  const [filters, setFilters] = useState<Filters>(NO_FILTERS)
  const [transactions, setTransactions] = useState<Transaction[]>()
  const [instruments, setInstruments] = useState<Map<string, string>>()
  const [review, setReview] = useState<RawRow[]>([])
  const [loadError, setLoadError] = useState<Error>()
  const [selected, setSelected] = useState<Transaction>()
  // Bumped after an Override changes, which re-derives every Transaction.
  const [version, setVersion] = useState(0)

  // The Instrument choices: every Instrument in the ledger.
  useEffect(() => {
    let cancelled = false
    listTransactions().then(
      (all) => {
        if (cancelled) return
        const found = new Map<string, string>()
        for (const t of all) {
          if (t.instrument) found.set(t.instrument.isin, t.instrument.name)
        }
        setInstruments(found)
      },
      (error: Error) => !cancelled && setLoadError(error)
    )
    return () => {
      cancelled = true
    }
  }, [version])

  useEffect(() => {
    let cancelled = false
    Promise.all([listTransactions(toQuery(filters)), reviewList()]).then(
      ([loaded, unclassified]) => {
        if (cancelled) return
        setTransactions(loaded)
        setReview(unclassified)
        setLoadError(undefined)
      },
      (error: Error) => !cancelled && setLoadError(error)
    )
    return () => {
      cancelled = true
    }
  }, [filters, version])

  const reload = () => {
    setSelected(undefined)
    setVersion((v) => v + 1)
  }

  const accountNames = useMemo(
    () => new Map((accounts ?? []).map((a) => [a.id, a.name])),
    [accounts]
  )

  const { sorted, sort, toggle } = useSorted(
    transactions,
    {
      date: (t) => `${t.date}-${String(t.id).padStart(12, "0")}`,
      type: (t) => transactionTypeLabels[t.transactionType],
      instrument: (t) => t.instrument?.name.toLowerCase(),
      account: (t) => accountNames.get(t.accountId),
      amount: (t) => (t.amount ? Number(t.amount.amount) : undefined),
    },
    { key: "date", direction: "desc" }
  )

  const set = (patch: Partial<Filters>) =>
    setFilters((current) => ({ ...current, ...patch }))

  const typeItems = [
    { label: "All types but Internal", value: ALL },
    ...TransactionTypeSchema.options.map((type) => ({
      label: transactionTypeLabels[type],
      value: type,
    })),
  ]
  const instrumentItems = [
    { label: "All Instruments", value: ALL },
    ...[...(instruments ?? new Map<string, string>())]
      .sort(([, a], [, b]) => a.localeCompare(b))
      .map(([isin, name]) => ({ label: name, value: isin })),
  ]
  const accountItems = [
    { label: "All Accounts", value: ALL },
    ...(accounts ?? []).map((a) => ({ label: a.name, value: String(a.id) })),
  ]

  return (
    <div className="flex flex-col gap-4 p-4 lg:p-6">
      {review.length > 0 ? (
        <ReviewCard rows={review} onChanged={reload} />
      ) : null}
      <div className="flex flex-wrap items-end gap-3">
        <Label className="flex flex-col items-start gap-1 text-xs">
          From
          <Input
            type="date"
            value={filters.from}
            onChange={(e) => set({ from: e.target.value })}
            className="w-40"
          />
        </Label>
        <Label className="flex flex-col items-start gap-1 text-xs">
          To
          <Input
            type="date"
            value={filters.to}
            onChange={(e) => set({ to: e.target.value })}
            className="w-40"
          />
        </Label>
        <FilterSelect
          label="Transaction Type"
          items={typeItems}
          render={(value) =>
            value === ALL ? undefined : (
              <TransactionTypeChip type={value as TransactionType} />
            )
          }
          value={filters.type}
          onChange={(type) => set({ type: type as Filters["type"] })}
        />
        <FilterSelect
          label="Instrument"
          items={instrumentItems}
          value={filters.isin}
          onChange={(isin) => set({ isin })}
        />
        <FilterSelect
          label="Account"
          items={accountItems}
          value={filters.account}
          onChange={(account) => set({ account })}
        />
        <Button
          variant="ghost"
          onClick={() => setFilters(NO_FILTERS)}
          disabled={filters === NO_FILTERS}
        >
          Clear filters
        </Button>
      </div>
      {loadError ? (
        <p className="text-sm text-destructive">
          Could not load Transactions: {loadError.message}
        </p>
      ) : sorted === undefined ? null : (
        <div className="overflow-x-auto rounded-lg border">
          <Table>
            <TableHeader className="bg-muted">
              <TableRow>
                <SortableHead column="date" sort={sort} onSort={toggle}>
                  Date
                </SortableHead>
                <SortableHead column="type" sort={sort} onSort={toggle}>
                  Type
                </SortableHead>
                <SortableHead column="instrument" sort={sort} onSort={toggle}>
                  Instrument
                </SortableHead>
                <SortableHead column="account" sort={sort} onSort={toggle}>
                  Account
                </SortableHead>
                <TableHead>Description</TableHead>
                <SortableHead
                  column="amount"
                  sort={sort}
                  onSort={toggle}
                  className="text-right"
                >
                  Amount
                </SortableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {sorted.length === 0 ? (
                <TableRow>
                  <TableCell
                    colSpan={6}
                    className="py-8 text-center text-muted-foreground"
                  >
                    No Transactions match these filters.
                  </TableCell>
                </TableRow>
              ) : (
                sorted.map((transaction) => (
                  <TableRow
                    key={transaction.id}
                    className="cursor-pointer"
                    onClick={() => setSelected(transaction)}
                  >
                    <TableCell className="tabular-nums">
                      {transaction.date}
                    </TableCell>
                    <TableCell>
                      <TransactionTypeChip type={transaction.transactionType} />
                    </TableCell>
                    <TableCell>
                      {transaction.instrument ? (
                        <div className="flex flex-col">
                          <span>{transaction.instrument.name}</span>
                          <span className="text-xs text-muted-foreground">
                            {transaction.instrument.isin}
                          </span>
                        </div>
                      ) : null}
                    </TableCell>
                    <TableCell className="text-muted-foreground">
                      {accountNames.get(transaction.accountId)}
                    </TableCell>
                    <TableCell className="max-w-80 truncate text-muted-foreground">
                      {transaction.description}
                    </TableCell>
                    <TableCell className="text-right tabular-nums">
                      {amountLabel(transaction)}
                    </TableCell>
                  </TableRow>
                ))
              )}
            </TableBody>
          </Table>
        </div>
      )}
      <Sheet
        open={selected !== undefined}
        onOpenChange={(open) => !open && setSelected(undefined)}
      >
        <SheetContent className="w-full data-[side=right]:sm:max-w-3xl">
          {selected ? (
            <TransactionDetail transaction={selected} onChanged={reload} />
          ) : null}
        </SheetContent>
      </Sheet>
    </div>
  )
}

/** The review list: rows no Classification Rule matched, awaiting an Override. */
function ReviewCard({
  rows,
  onChanged,
}: {
  rows: RawRow[]
  onChanged: () => void
}) {
  const [error, setError] = useState<string>()
  const [busy, setBusy] = useState(false)

  async function assign(row: RawRow, type: OverrideType) {
    setBusy(true)
    setError(undefined)
    try {
      await setOverride(row.accountId, [row.fingerprint], type)
      onChanged()
    } catch (caught) {
      setError((caught as Error).message)
    } finally {
      setBusy(false)
    }
  }

  return (
    <Card>
      <CardHeader>
        <CardTitle>Needs review ({rows.length})</CardTitle>
        <CardDescription>
          Rows Spectra could not classify. Assign a type to each; your choice is
          kept across re-imports.
        </CardDescription>
      </CardHeader>
      <CardContent className="flex max-h-[32rem] flex-col gap-3 overflow-y-auto text-sm">
        {error ? <p className="text-destructive">{error}</p> : null}
        {rows.map((row) => (
          <div
            key={row.id}
            className="flex flex-col gap-2 rounded-lg border p-3"
          >
            <div className="flex flex-wrap items-center gap-3">
              <span className="flex-1 text-muted-foreground">
                {row.fileName}, row {row.rowNumber}
              </span>
              <TypePicker
                value={null}
                disabled={busy}
                onChange={(type) => void assign(row, type)}
              />
            </div>
            <RawRowsTable
              columns={row.columns}
              rows={[{ key: row.id, cells: row.cells }]}
            />
          </div>
        ))}
      </CardContent>
    </Card>
  )
}

/** A Transaction with its Raw Rows verbatim, and "change type" via Override. */
function TransactionDetail({
  transaction,
  onChanged,
}: {
  transaction: Transaction
  onChanged: () => void
}) {
  const [rows, setRows] = useState<RawRow[]>()
  const [error, setError] = useState<string>()
  const [busy, setBusy] = useState(false)

  useEffect(() => {
    let cancelled = false
    rawRows(transaction.rawRowIds).then(
      (loaded) => !cancelled && setRows(loaded),
      (caught: Error) => !cancelled && setError(caught.message)
    )
    return () => {
      cancelled = true
    }
  }, [transaction])

  const fingerprints = rows?.map((r) => r.fingerprint) ?? []
  const overridden = rows?.some((r) => r.overrideType !== null) ?? false

  async function change(action: () => Promise<null>) {
    setBusy(true)
    setError(undefined)
    try {
      await action()
      onChanged()
    } catch (caught) {
      setError((caught as Error).message)
      setBusy(false)
    }
  }

  return (
    <>
      <SheetHeader>
        <SheetTitle className="flex items-center gap-2">
          <TransactionTypeChip type={transaction.transactionType} />
          {transaction.instrument?.name ?? transaction.description}
        </SheetTitle>
        <SheetDescription>
          {transaction.date}
          {amountLabel(transaction) ? `, ${amountLabel(transaction)}` : ""}
        </SheetDescription>
      </SheetHeader>
      <div className="flex flex-col gap-4 overflow-y-auto px-4 pb-4">
        <div className="flex flex-wrap items-center gap-2">
          <span className="text-muted-foreground">Change type</span>
          <TypePicker
            value={null}
            placeholder={
              <TransactionTypeChip type={transaction.transactionType} />
            }
            disabled={busy || rows === undefined}
            onChange={(type) =>
              void change(() =>
                setOverride(transaction.accountId, fingerprints, type)
              )
            }
          />
          {overridden ? (
            <Button
              variant="ghost"
              size="sm"
              disabled={busy}
              onClick={() =>
                void change(() =>
                  clearOverride(transaction.accountId, fingerprints)
                )
              }
            >
              Clear Override
            </Button>
          ) : null}
        </div>
        <p className="text-xs text-muted-foreground">
          Changing the type sets an Override on these rows; Transactions are
          re-derived and the Override is kept across re-imports.
        </p>
        {error ? <p className="text-destructive">{error}</p> : null}
        {rows ? (
          <div className="flex flex-col gap-2">
            <h3 className="font-medium">Raw Rows ({rows.length})</h3>
            <RawRowsTable
              columns={rows[0]?.columns ?? []}
              rows={rows.map((r) => ({ key: r.id, cells: r.cells }))}
            />
          </div>
        ) : null}
      </div>
    </>
  )
}

function FilterSelect({
  label,
  items,
  value,
  onChange,
  render = () => undefined,
}: {
  label: string
  items: { label: string; value: string }[]
  value: string
  onChange: (value: string) => void
  /** Custom content for an item; `undefined` falls back to its label. */
  render?: (value: string) => ReactNode
}) {
  const content = (item: { label: string; value: string }) =>
    render(item.value) ?? item.label

  return (
    <div className="flex flex-col gap-1">
      <span className="text-xs font-medium">{label}</span>
      <Select
        items={items}
        value={value}
        onValueChange={(next) => next !== null && onChange(next)}
      >
        <SelectTrigger className="min-w-40" aria-label={label}>
          <SelectValue>
            {(current: string) => {
              const item = items.find((i) => i.value === current)
              return item ? content(item) : current
            }}
          </SelectValue>
        </SelectTrigger>
        <SelectContent>
          {items.map((item) => (
            <SelectItem key={item.value} value={item.value}>
              {content(item)}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </div>
  )
}
