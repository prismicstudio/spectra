import { ImportReportView } from "@/components/import/import-report-view"
import { NewAccountNameField } from "@/components/import/new-account-name-field"
import { Button } from "@/components/ui/button"
import type { ImportFlow } from "@/hooks/use-import"

/**
 * The import flow's preview, once it has one: the report, the new Account's
 * name (when importing into one), and Commit / Cancel.
 */
export function ImportPreview({ flow }: { flow: ImportFlow }) {
  if (!flow.report) return null
  const busy = flow.busy !== undefined
  return (
    <ImportReportView
      title="Preview"
      report={flow.report}
      onAssign={flow.canAssign ? flow.assign : undefined}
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
      {flow.canAssign ? null : (
        <NewAccountNameField
          value={flow.accountName}
          onChange={flow.setAccountName}
          problem={flow.accountNameProblem}
          disabled={busy}
        />
      )}
    </ImportReportView>
  )
}
