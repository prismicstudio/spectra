import type { ReactNode } from "react"
import { TriangleAlertIcon } from "lucide-react"

import type { ImportReport } from "@/api/imports"
import { formatMoney } from "@/api/money"
import { RawRowsTable } from "@/components/raw-rows-table"
import { TransactionTypeChip } from "@/components/transaction-type-chip"
import { TypePicker, type OverrideType } from "@/components/type-picker"
import { LabelValueList, LabelValueRow } from "@/components/ui/label-value-list"

/**
 * What an Import does (preview) or did (commit): row counts, rows per
 * Transaction Type, warnings and the Unclassified Transactions to review.
 */
export function ImportReportView({
  title,
  report,
  action,
  onAssign,
  unclassifiedNote = "You can assign their types under Transactions after the Import.",
  children,
}: {
  title: ReactNode
  report: ImportReport
  action: ReactNode
  /** Set during preview: assigns an Override to an Unclassified Transaction's rows. */
  onAssign?: (fingerprints: string[], type: OverrideType) => Promise<void>
  /** Where to review Unclassified rows, when they cannot be assigned here. */
  unclassifiedNote?: ReactNode
  /** Shown between the header and the counts, e.g. a new Account's name. */
  children?: ReactNode
}) {
  return (
    <section className="border-t px-sheet py-section-lg">
      <header>
        <h2 className="flex items-center gap-2 text-sm font-medium">{title}</h2>
        <p className="mt-0.5 text-[13px] text-muted-foreground">
          {report.broker} {report.exportKind} export “{report.fileName}”
          {report.firstDate && report.lastDate
            ? `, ${report.firstDate} to ${report.lastDate}`
            : ""}
        </p>
      </header>

      {children ? <div className="mt-6">{children}</div> : null}

      <div className="mt-6 grid gap-x-12 gap-y-8 lg:grid-cols-2">
        <LabelValueList title="Rows">
          <LabelValueRow label="Rows in file">{report.totalRows}</LabelValueRow>
          <LabelValueRow label="Already imported">
            {report.duplicateRows}
          </LabelValueRow>
          <LabelValueRow label="New" total>
            {report.newRows}
          </LabelValueRow>
        </LabelValueList>
        <LabelValueList title="Rows per Transaction Type">
          {report.rowsByType.map((count) => (
            <LabelValueRow
              key={count.transactionType}
              label={<TransactionTypeChip type={count.transactionType} />}
            >
              {count.rows}
            </LabelValueRow>
          ))}
        </LabelValueList>
      </div>

      {report.warnings.length > 0 ? (
        <ul className="mt-6 flex flex-col gap-2">
          {report.warnings.map((warning) => (
            <li
              key={warning}
              className="flex items-start gap-2 rounded-md bg-tx-unclassified/15 px-3 py-2 text-[13px]"
            >
              <TriangleAlertIcon
                aria-hidden
                className="mt-0.5 size-3.5 shrink-0"
              />
              {warning}
            </li>
          ))}
        </ul>
      ) : null}

      {report.unclassified.length > 0 ? (
        <div className="mt-8">
          <h3 className="flex items-center gap-2 text-sm font-medium">
            <TransactionTypeChip type="unclassified" />
            {report.unclassified.length}{" "}
            {report.unclassified.length === 1 ? "Transaction" : "Transactions"}
          </h3>
          <p className="mt-1.5 max-w-2xl text-[13px] text-pretty text-muted-foreground">
            Rows Spectra does not understand yet. They are kept, never dropped.{" "}
            {onAssign
              ? "Assign a type now if you know it, or import anyway and review them later under Transactions."
              : unclassifiedNote}
          </p>
          <ul className="mt-4 flex max-h-[32rem] flex-col overflow-y-auto border-t">
            {report.unclassified.map((transaction) => {
              const fingerprints = transaction.rows.map((r) => r.fingerprint)
              return (
                <li
                  key={fingerprints.join()}
                  className="flex flex-col gap-2.5 border-b py-3"
                >
                  <div className="flex flex-wrap items-center gap-x-4 gap-y-2 text-[13px]">
                    <span className="text-muted-foreground">
                      {transaction.date}
                    </span>
                    <span className="min-w-0 flex-1 truncate">
                      {transaction.instrument
                        ? `${transaction.instrument.name}: `
                        : ""}
                      {transaction.description}
                    </span>
                    {transaction.amount ? (
                      <span>{formatMoney(transaction.amount)}</span>
                    ) : null}
                    {onAssign ? (
                      <TypePicker
                        value={null}
                        onChange={(type) => void onAssign(fingerprints, type)}
                      />
                    ) : null}
                  </div>
                  <RawRowsTable
                    columns={report.columns}
                    rows={transaction.rows.map((r) => ({
                      key: r.fingerprint,
                      cells: r.cells,
                    }))}
                  />
                </li>
              )
            })}
          </ul>
        </div>
      ) : null}

      <div className="mt-7 flex flex-wrap gap-2">{action}</div>
    </section>
  )
}
