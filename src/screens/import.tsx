import { CheckCircle2Icon, FileTextIcon } from "lucide-react"
import { Link, useSearchParams } from "react-router"

import type { Account } from "@/api/accounts"
import { ChooseExportButton } from "@/components/import/choose-export-button"
import { ExportHelp } from "@/components/import/export-help"
import { ImportReportView } from "@/components/import/import-report-view"
import { ImportTargetPicker } from "@/components/import/import-target-picker"
import { NewAccountNameField } from "@/components/import/new-account-name-field"
import { ErrorMessage, LoadingMessage } from "@/components/status-message"
import { Button } from "@/components/ui/button"
import { useAccounts } from "@/hooks/use-accounts"
import { useImport } from "@/hooks/use-import"
import { initialTargetChoice, NEW_ACCOUNT } from "@/lib/import-target"

/**
 * Imports an export into an Account. `?account=<id>` preselects that
 * Account; without it (or with no Accounts) "New Account…" is preselected.
 */
export function ImportScreen() {
  const { accounts, loadError, reload } = useAccounts()
  const [search] = useSearchParams()

  if (loadError) {
    return (
      <ErrorMessage detail={loadError.message} className="p-6">
        Could not load Accounts.
      </ErrorMessage>
    )
  }
  if (accounts === undefined) return null
  return (
    <ImportFlow
      accounts={accounts}
      initialTarget={initialTargetChoice(accounts, search.get("account"))}
      onCommitted={reload}
    />
  )
}

function ImportFlow({
  accounts,
  initialTarget,
  onCommitted,
}: {
  accounts: Account[]
  initialTarget: ReturnType<typeof initialTargetChoice>
  onCommitted: () => Promise<void>
}) {
  const flow = useImport({ accounts, initialTarget, onCommitted })
  const busy = flow.busy !== undefined
  const newAccount = flow.target === NEW_ACCOUNT
  const importedInto = accounts.find(
    (a) => a.id === flow.committed?.accountId
  )?.name

  return (
    <div className="grid xl:grid-cols-[minmax(0,1fr)_320px]">
      <div className="min-w-0">
        <section className="px-sheet pt-8 pb-7">
          <h2 className="text-[17px] font-semibold tracking-tight">
            Import a broker export
          </h2>
          <p className="mt-1.5 max-w-xl text-[13.5px] leading-relaxed text-pretty text-muted-foreground">
            Choose the Account, or a new one, then the export file. You will see
            a preview before anything is saved; importing an export that
            overlaps an earlier one only adds the new rows.
          </p>
          <div className="mt-5 flex flex-wrap items-center gap-2">
            <ImportTargetPicker
              accounts={accounts}
              value={flow.target}
              onChange={(choice) => void flow.changeTarget(choice)}
              disabled={busy}
            />
            <ChooseExportButton
              onChosen={(path) => void flow.chooseFile(path)}
              disabled={busy}
            />
            {flow.file && !flow.report && !busy ? (
              <span className="flex items-center gap-1.5 text-[13px] text-muted-foreground">
                <FileTextIcon aria-hidden className="size-3.5" />
                {fileName(flow.file)}
              </span>
            ) : null}
            {busy ? (
              <LoadingMessage className="ml-1">{flow.busy}</LoadingMessage>
            ) : null}
          </div>
          {flow.error ? (
            <ErrorMessage className="mt-3">{flow.error}</ErrorMessage>
          ) : null}
        </section>

        {flow.report ? (
          <ImportReportView
            title="Preview"
            report={flow.report}
            onAssign={flow.canAssign ? flow.assign : undefined}
            unclassifiedNote="You can assign their types under Transactions after the Import."
            action={
              <div className="flex gap-2">
                <Button
                  onClick={() => void flow.commit()}
                  disabled={busy || flow.accountNameProblem !== undefined}
                >
                  Import {flow.report.newRows} new rows
                </Button>
                <Button
                  variant="ghost"
                  onClick={() => void flow.cancel()}
                  disabled={busy}
                >
                  Cancel
                </Button>
              </div>
            }
          >
            {newAccount ? (
              <NewAccountNameField
                value={flow.accountName}
                onChange={flow.setAccountName}
                problem={flow.accountNameProblem}
                disabled={busy}
              />
            ) : null}
          </ImportReportView>
        ) : null}

        {flow.committed ? (
          <ImportReportView
            title={
              <>
                <CheckCircle2Icon
                  aria-hidden
                  className="size-4 text-positive"
                />
                Imported
                {importedInto ? ` into ${importedInto}` : ""}
              </>
            }
            report={flow.committed}
            action={
              <Button nativeButton={false} render={<Link to="/transactions" />}>
                View Transactions
              </Button>
            }
          />
        ) : null}
      </div>

      <ExportHelp className="border-t px-sheet py-section-lg xl:border-t-0 xl:border-l" />
    </div>
  )
}

/** The file name of `path`, on any platform. */
function fileName(path: string) {
  return path.split(/[\\/]/).pop() ?? path
}
