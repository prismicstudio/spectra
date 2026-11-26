import { useEffect, useState } from "react"

import { formatMoney } from "@/api/money"
import {
  listTransactions,
  transactionTypeLabels,
  type Transaction,
} from "@/api/transactions"
import { RequiresImports } from "@/components/requires-imports"
import { Badge } from "@/components/ui/badge"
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
  const [loadError, setLoadError] = useState<Error>()

  useEffect(() => {
    let cancelled = false
    listTransactions().then(
      (loaded) => !cancelled && setTransactions(loaded),
      (error: Error) => !cancelled && setLoadError(error)
    )
    return () => {
      cancelled = true
    }
  }, [])

  if (loadError) {
    return (
      <p className="p-6 text-sm text-destructive">
        Could not load Transactions: {loadError.message}
      </p>
    )
  }
  if (transactions === undefined) return null

  return (
    <div className="p-4 lg:p-6">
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
              <TableRow key={transaction.id}>
                <TableCell className="tabular-nums">
                  {transaction.date}
                </TableCell>
                <TableCell>
                  <Badge
                    variant={
                      transaction.transactionType === "unclassified"
                        ? "destructive"
                        : "outline"
                    }
                  >
                    {transactionTypeLabels[transaction.transactionType]}
                  </Badge>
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
    </div>
  )
}
