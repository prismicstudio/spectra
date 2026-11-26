import { useEffect, useState } from "react"

import { formatMoney } from "@/api/money"
import {
  clearOverride,
  rawRows,
  reviewList,
  setOverride,
  type RawRow,
} from "@/api/overrides"
import {
  listTransactions,
  transactionTypeLabels,
  type Transaction,
} from "@/api/transactions"
import { RawRowsTable } from "@/components/raw-rows-table"
import { RequiresImports } from "@/components/requires-imports"
import { TypePicker, type OverrideType } from "@/components/type-picker"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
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

export function TransactionsScreen() {
  return (
    <RequiresImports>
      <TransactionsLedger />
    </RequiresImports>
  )
}

function TransactionsLedger() {
  const [transactions, setTransactions] = useState<Transaction[]>()
  const [review, setReview] = useState<RawRow[]>([])
  const [loadError, setLoadError] = useState<Error>()
  const [selected, setSelected] = useState<Transaction>()
  // Bumped after an Override changes, which re-derives every Transaction.
  const [version, setVersion] = useState(0)

  useEffect(() => {
    let cancelled = false
    Promise.all([listTransactions(), reviewList()]).then(
      ([loaded, unclassified]) => {
        if (cancelled) return
        setTransactions(loaded)
        setReview(unclassified)
      },
      (error: Error) => !cancelled && setLoadError(error)
    )
    return () => {
      cancelled = true
    }
  }, [version])

  const reload = () => {
    setSelected(undefined)
    setVersion((v) => v + 1)
  }

  if (loadError) {
    return (
      <p className="p-6 text-sm text-destructive">
        Could not load Transactions: {loadError.message}
      </p>
    )
  }
  if (transactions === undefined) return null

  return (
    <div className="flex flex-col gap-6 p-4 lg:p-6">
      {review.length > 0 ? (
        <ReviewCard rows={review} onChanged={reload} />
      ) : null}
      <div className="overflow-hidden rounded-lg border">
        <Table>
          <TableHeader className="bg-muted">
            <TableRow>
              <TableHead>Date</TableHead>
              <TableHead>Type</TableHead>
              <TableHead>Instrument</TableHead>
              <TableHead>Description</TableHead>
              <TableHead className="text-right">Amount</TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {transactions.map((transaction) => (
              <TableRow
                key={transaction.id}
                className="cursor-pointer"
                onClick={() => setSelected(transaction)}
              >
                <TableCell className="tabular-nums">
                  {transaction.date}
                </TableCell>
                <TableCell>
                  <TypeBadge transaction={transaction} />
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
                <TableCell className="max-w-80 truncate text-muted-foreground">
                  {transaction.description}
                </TableCell>
                <TableCell className="text-right tabular-nums">
                  {transaction.amount ? formatMoney(transaction.amount) : ""}
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </div>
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

function TypeBadge({ transaction }: { transaction: Transaction }) {
  return (
    <Badge
      variant={
        transaction.transactionType === "unclassified"
          ? "destructive"
          : "outline"
      }
    >
      {transactionTypeLabels[transaction.transactionType]}
    </Badge>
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
          <TypeBadge transaction={transaction} />
          {transaction.instrument?.name ?? transaction.description}
        </SheetTitle>
        <SheetDescription>
          {transaction.date}
          {transaction.amount ? `, ${formatMoney(transaction.amount)}` : ""}
        </SheetDescription>
      </SheetHeader>
      <div className="flex flex-col gap-4 overflow-y-auto px-4 pb-4">
        <div className="flex flex-wrap items-center gap-2">
          <span className="text-muted-foreground">Change type</span>
          <TypePicker
            value={null}
            placeholder={transactionTypeLabels[transaction.transactionType]}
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
