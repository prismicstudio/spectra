import { useState, type ReactNode } from "react"
import { open } from "@tauri-apps/plugin-dialog"
import { CheckCircle2Icon, FileUpIcon } from "lucide-react"
import { Link } from "react-router"

import type { Account } from "@/api/accounts"
import {
  cancelImportPreview,
  commitImport,
  previewImport,
  type ImportReport,
} from "@/api/imports"
import { formatMoney } from "@/api/money"
import { setOverride } from "@/api/overrides"
import { TransactionTypeChip } from "@/components/transaction-type-chip"
import { EmptyState } from "@/components/empty-state"
import { RawRowsTable } from "@/components/raw-rows-table"
import { TypePicker, type OverrideType } from "@/components/type-picker"
import { Button } from "@/components/ui/button"
import {
  Card,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { useAccounts } from "@/hooks/use-accounts"

type Step =
  | { kind: "pick" }
  | { kind: "busy"; message: string }
  | { kind: "preview"; path: string; report: ImportReport }
  | { kind: "done"; report: ImportReport }

export function ImportScreen() {
  const { accounts, loadError } = useAccounts()

  if (loadError) {
    return <ErrorText>Could not load Accounts: {loadError.message}</ErrorText>
  }
  if (accounts === undefined) return null
  if (accounts.length === 0) {
    return (
      <EmptyState
        icon={FileUpIcon}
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
      setError((caught as Error).message)
      setStep(previous)
    }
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
    <div className="flex flex-col gap-6 p-4 lg:p-6">
      <Card>
        <CardHeader>
          <CardTitle>Import a broker export</CardTitle>
          <CardDescription>
            Choose the Account, then the export file. You will see a preview
            before anything is saved; importing an export that overlaps an
            earlier one only adds the new rows.
          </CardDescription>
        </CardHeader>
        <CardContent className="flex flex-wrap items-center gap-3">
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
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          <Button onClick={chooseFile} disabled={step.kind === "busy"}>
            <FileUpIcon />
            Choose file…
          </Button>
          {step.kind === "busy" ? (
            <span className="text-sm text-muted-foreground">
              {step.message}
            </span>
          ) : null}
        </CardContent>
        {error ? (
          <CardFooter>
            <ErrorText>{error}</ErrorText>
          </CardFooter>
        ) : null}
      </Card>

      {step.kind === "preview" ? (
        <ReportCard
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
        <ReportCard
          title={
            <span className="flex items-center gap-2">
              <CheckCircle2Icon className="size-5 text-primary" />
              Imported
            </span>
          }
          report={step.report}
          action={
            <Button nativeButton={false} render={<Link to="/transactions" />}>
              View Transactions
            </Button>
          }
        />
      ) : null}

      <ExportHelp />
    </div>
  )
}

function ReportCard({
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
    <Card>
      <CardHeader>
        <CardTitle>{title}</CardTitle>
        <CardDescription>
          {report.broker} {report.exportKind} export “{report.fileName}”
          {report.firstDate && report.lastDate
            ? `, ${report.firstDate} to ${report.lastDate}`
            : ""}
        </CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-4 text-sm">
        <dl className="grid grid-cols-3 gap-3">
          <Stat label="Rows in file" value={report.totalRows} />
          <Stat label="New" value={report.newRows} />
          <Stat label="Already imported" value={report.duplicateRows} />
        </dl>
        <div>
          <h3 className="mb-2 font-medium">Rows per Transaction Type</h3>
          <ul className="divide-y rounded-lg border">
            {report.rowsByType.map((count) => (
              <li
                key={count.transactionType}
                className="flex justify-between px-3 py-1.5"
              >
                <TransactionTypeChip type={count.transactionType} />
                <span className="tabular-nums">{count.rows}</span>
              </li>
            ))}
          </ul>
        </div>
        {report.warnings.map((warning) => (
          <p key={warning} className="text-amber-600 dark:text-amber-400">
            {warning}
          </p>
        ))}
        {report.unclassified.length > 0 ? (
          <div>
            <h3 className="mb-1 font-medium">
              Unclassified ({report.unclassified.length})
            </h3>
            <p className="mb-2 text-muted-foreground">
              Rows Spectra does not understand yet. They are kept, never
              dropped.{" "}
              {onAssign
                ? "Assign a type now if you know it, or import anyway and review them later under Transactions."
                : "Review them under Transactions."}
            </p>
            <ul className="flex max-h-[32rem] flex-col gap-3 overflow-y-auto">
              {report.unclassified.map((transaction) => {
                const fingerprints = transaction.rows.map((r) => r.fingerprint)
                return (
                  <li
                    key={fingerprints.join()}
                    className="flex flex-col gap-2 rounded-lg border p-3"
                  >
                    <div className="flex flex-wrap items-center gap-3">
                      <span className="tabular-nums">{transaction.date}</span>
                      <span className="flex-1 truncate">
                        {transaction.instrument
                          ? `${transaction.instrument.name}: `
                          : ""}
                        {transaction.description}
                      </span>
                      <span className="tabular-nums">
                        {transaction.amount
                          ? formatMoney(transaction.amount)
                          : ""}
                      </span>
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
      </CardContent>
      <CardFooter>{action}</CardFooter>
    </Card>
  )
}

function Stat({ label, value }: { label: string; value: number }) {
  return (
    <div className="rounded-lg border px-3 py-2">
      <dt className="text-muted-foreground">{label}</dt>
      <dd className="text-lg font-medium tabular-nums">{value}</dd>
    </div>
  )
}

function ExportHelp() {
  return (
    <Card>
      <CardHeader>
        <CardTitle>How to export from DEGIRO</CardTitle>
        <CardDescription>
          Spectra reads DEGIRO's Account statement, in any language. The
          Transactions and Portfolio exports miss dividends, deposits and fees,
          so they are not accepted.
        </CardDescription>
      </CardHeader>
      <CardContent>
        <ol className="list-decimal space-y-1 pl-5 text-sm">
          <li>Log in to DEGIRO on the web.</li>
          <li>
            Open <strong>Inbox → Account statement</strong> (Dutch:{" "}
            <em>Postvak → Rekeningoverzicht</em>).
          </li>
          <li>
            Set the start date before your first deposit and the end date to
            today.
          </li>
          <li>
            Click <strong>Export</strong> and choose <strong>CSV</strong>.
            Import the downloaded <code>Account.csv</code> here.
          </li>
        </ol>
      </CardContent>
    </Card>
  )
}

function ErrorText({ children }: { children: ReactNode }) {
  return <p className="text-sm text-destructive">{children}</p>
}
