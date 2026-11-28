import { useState, type ReactNode } from "react"
import { open } from "@tauri-apps/plugin-dialog"
import {
  CheckCircle2Icon,
  FileUpIcon,
  TriangleAlertIcon,
  WalletIcon,
} from "lucide-react"
import { Link } from "react-router"

import type { Account } from "@/api/accounts"
import {
  brokerMismatchMessage,
  cancelImportPreview,
  commitImport,
  previewImport,
  type ImportReport,
} from "@/api/imports"
import { formatMoney } from "@/api/money"
import { setOverride } from "@/api/overrides"
import { EmptyState } from "@/components/empty-state"
import { RawRowsTable } from "@/components/raw-rows-table"
import { ErrorMessage, LoadingMessage } from "@/components/status-message"
import { TransactionTypeChip } from "@/components/transaction-type-chip"
import { TypePicker, type OverrideType } from "@/components/type-picker"
import { Button } from "@/components/ui/button"
import { LabelValueList, LabelValueRow } from "@/components/ui/label-value-list"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { useAccounts } from "@/hooks/use-accounts"
import { CommandError } from "@/lib/ipc"

type Step =
  | { kind: "pick" }
  | { kind: "busy"; message: string }
  | { kind: "preview"; path: string; report: ImportReport }
  | { kind: "done"; report: ImportReport }

export function ImportScreen() {
  const { accounts, loadError } = useAccounts()

  if (loadError) {
    return (
      <ErrorMessage detail={loadError.message} className="p-6">
        Could not load Accounts.
      </ErrorMessage>
    )
  }
  if (accounts === undefined) return null
  if (accounts.length === 0) {
    return (
      <EmptyState
        icon={WalletIcon}
        title="Create an Account first"
        description="Every Import lands in an Account. Create one for your broker account in Settings, then come back to import its export."
        action={
          <Button nativeButton={false} render={<Link to="/settings" />}>
            Manage Accounts
          </Button>
        }
      />
    )
  }
  return <ImportFlow accounts={accounts} />
}

function ImportFlow({ accounts }: { accounts: Account[] }) {
  const [accountId, setAccountId] = useState(accounts[0].id)
  const [step, setStep] = useState<Step>({ kind: "pick" })
  const [error, setError] = useState<string>()

  async function run(message: string, action: () => Promise<Step>) {
    const previous = step
    setError(undefined)
    setStep({ kind: "busy", message })
    try {
      setStep(await action())
    } catch (caught) {
      setError(errorMessage(caught as Error))
      setStep(previous)
    }
  }

  function errorMessage(error: Error) {
    const account = accounts.find((a) => a.id === accountId)
    if (error instanceof CommandError && error.brokers && account) {
      return brokerMismatchMessage(account.name, error.brokers)
    }
    return error.message
  }

  async function chooseFile() {
    const path = await open({
      title: "Choose a DEGIRO Account statement",
      multiple: false,
      directory: false,
      filters: [{ name: "CSV export", extensions: ["csv"] }],
    })
    if (path === null) return
    await run("Reading export…", async () => ({
      kind: "preview",
      path,
      report: await previewImport(accountId, path),
    }))
  }

  return (
    <div className="grid xl:grid-cols-[minmax(0,1fr)_320px]">
      <div className="min-w-0">
        <section className="px-sheet pt-8 pb-7">
          <h2 className="text-[17px] font-semibold tracking-tight">
            Import a broker export
          </h2>
          <p className="mt-1.5 max-w-xl text-[13.5px] leading-relaxed text-pretty text-muted-foreground">
            Choose the Account, then the export file. You will see a preview
            before anything is saved; importing an export that overlaps an
            earlier one only adds the new rows.
          </p>
          <div className="mt-5 flex flex-wrap items-center gap-2">
            <Select
              items={accounts.map((a) => ({ label: a.name, value: a.id }))}
              value={accountId}
              onValueChange={(value) => {
                if (value !== null) setAccountId(value)
                setStep({ kind: "pick" })
              }}
              disabled={step.kind === "busy"}
            >
              <SelectTrigger className="min-w-48" aria-label="Account">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {accounts.map((account) => (
                  <SelectItem key={account.id} value={account.id}>
                    {account.name}
                    {account.broker ? (
                      <span className="text-muted-foreground">
                        {account.broker}
                      </span>
                    ) : null}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
            <Button onClick={chooseFile} disabled={step.kind === "busy"}>
              <FileUpIcon />
              Choose file…
            </Button>
            {step.kind === "busy" ? (
              <LoadingMessage className="ml-1">{step.message}</LoadingMessage>
            ) : null}
          </div>
          {error ? <ErrorMessage className="mt-3">{error}</ErrorMessage> : null}
        </section>

        {step.kind === "preview" ? (
          <ReportSection
            title="Preview"
            report={step.report}
            onAssign={(fingerprints, type) => {
              const { path } = step
              return run("Assigning type…", async () => {
                await setOverride(accountId, fingerprints, type)
                return {
                  kind: "preview",
                  path,
                  report: await previewImport(accountId, path),
                }
              })
            }}
            action={
              <div className="flex gap-2">
                <Button
                  onClick={() =>
                    run("Importing…", async () => ({
                      kind: "done",
                      report: await commitImport(accountId, step.path),
                    }))
                  }
                >
                  Import {step.report.newRows} new rows
                </Button>
                <Button
                  variant="ghost"
                  onClick={() =>
                    run("Cancelling…", async () => {
                      await cancelImportPreview(accountId)
                      return { kind: "pick" }
                    })
                  }
                >
                  Cancel
                </Button>
              </div>
            }
          />
        ) : null}

        {step.kind === "done" ? (
          <ReportSection
            title={
              <>
                <CheckCircle2Icon
                  aria-hidden
                  className="size-4 text-positive"
                />
                Imported
              </>
            }
            report={step.report}
            action={
              <Button nativeButton={false} render={<Link to="/transactions" />}>
                View Transactions
              </Button>
            }
          />
        ) : null}
      </div>

      <ExportHelp />
    </div>
  )
}

function ReportSection({
  title,
  report,
  action,
  onAssign,
}: {
  title: ReactNode
  report: ImportReport
  action: ReactNode
  /** Set during preview: assigns an Override to an Unclassified Transaction's rows. */
  onAssign?: (fingerprints: string[], type: OverrideType) => Promise<void>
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
              : "Review them under Transactions."}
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

const exportSteps: ReactNode[] = [
  "Log in to DEGIRO on the web.",
  <>
    Open <strong className="font-medium">Inbox → Account statement</strong>{" "}
    (Dutch: <em>Postvak → Rekeningoverzicht</em>).
  </>,
  "Set the start date before your first deposit and the end date to today.",
  <>
    Click <strong className="font-medium">Export</strong> and choose{" "}
    <strong className="font-medium">CSV</strong>. Import the downloaded{" "}
    <code className="font-mono text-xs">Account.csv</code> here.
  </>,
]

function ExportHelp() {
  return (
    <aside className="border-t px-sheet py-section-lg xl:border-t-0 xl:border-l">
      <h2 className="text-sm font-medium">How to export from DEGIRO</h2>
      <p className="mt-1 text-[13px] leading-relaxed text-pretty text-muted-foreground">
        Spectra reads DEGIRO's Account statement, in any language. The
        Transactions and Portfolio exports miss dividends, deposits and fees, so
        they are not accepted.
      </p>
      <ol className="mt-5 flex flex-col gap-3 text-[13px] leading-relaxed">
        {exportSteps.map((step, i) => (
          <li key={i} className="flex gap-3">
            <span
              aria-hidden
              className="mt-px flex size-5 shrink-0 items-center justify-center rounded-full bg-secondary text-[11px] font-medium text-muted-foreground"
            >
              {i + 1}
            </span>
            <span className="min-w-0">{step}</span>
          </li>
        ))}
      </ol>
    </aside>
  )
}
