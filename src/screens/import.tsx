import { useNavigate, useSearchParams } from "react-router"

import type { Account } from "@/api/accounts"
import type { ImportReport } from "@/api/imports"
import { ExportHelp } from "@/components/import/export-help"
import { ImportFileRow } from "@/components/import/import-file-row"
import { ImportPreview } from "@/components/import/import-preview"
import { ImportTargetPicker } from "@/components/import/import-target-picker"
import { ErrorMessage } from "@/components/status-message"
import { useAccounts } from "@/hooks/use-accounts"
import { useImport } from "@/hooks/use-import"
import { refresh } from "@/hooks/use-market-data"
import { initialTargetChoice, type TargetChoice } from "@/lib/import-target"
import type { AccountsLocationState } from "./accounts"

/**
 * Imports an export into an Account. `?account=<id>` preselects that
 * Account; without it (or with no Accounts) "New Account…" is preselected.
 * After the commit it returns to the Accounts screen, which shows the Import,
 * and fetches prices for any new Instruments.
 */
export function ImportScreen() {
  const { accounts, loadError } = useAccounts()
  const [search] = useSearchParams()
  const navigate = useNavigate()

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
      onCommitted={(imported) => {
        // The Import may add Instruments without prices yet.
        void refresh(true)
        const state: AccountsLocationState = { imported }
        void navigate("/accounts", { state })
      }}
    />
  )
}

function ImportFlow({
  accounts,
  initialTarget,
  onCommitted,
}: {
  accounts: Account[]
  initialTarget: TargetChoice
  onCommitted: (report: ImportReport) => void
}) {
  const flow = useImport({ initialTarget, onCommitted })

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
          <ImportFileRow flow={flow}>
            <ImportTargetPicker
              accounts={accounts}
              value={flow.target}
              onChange={(choice) => void flow.changeTarget(choice)}
              disabled={flow.busy !== undefined}
            />
          </ImportFileRow>
        </section>

        <ImportPreview flow={flow} />
      </div>

      <ExportHelp className="border-t px-sheet py-section-lg xl:border-t-0 xl:border-l" />
    </div>
  )
}
