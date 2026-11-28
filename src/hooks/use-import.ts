import { useState } from "react"

import type { Account } from "@/api/accounts"
import {
  brokerMismatchMessage,
  cancelImportPreview,
  commitImport,
  previewImport,
  type ImportReport,
} from "@/api/imports"
import { setOverride } from "@/api/overrides"
import type { OverrideType } from "@/components/type-picker"
import {
  accountNameProblem,
  importTarget,
  NEW_ACCOUNT,
  overridesAllowed,
  uniqueAccountName,
  type TargetChoice,
} from "@/lib/import-target"
import { CommandError } from "@/lib/ipc"

/**
 * The import flow's state, shared by every screen that imports (the import
 * screen, onboarding): the target, the chosen file (kept across target
 * changes, e.g. after a Broker mismatch), its preview and the commit.
 *
 * Phases, in order of precedence: `busy`, `committed` (done), `report`
 * (previewing `file` into `target`), else picking a file (possibly with
 * `file` kept and `error` saying why it has no preview).
 */
export function useImport({
  accounts,
  initialTarget,
  onCommitted,
}: {
  /** The current Accounts: the picker's choices and the taken names. */
  accounts: Account[]
  initialTarget: TargetChoice
  /** After a commit, e.g. to reload the Accounts or leave the flow. */
  onCommitted?: (report: ImportReport) => void | Promise<void>
}) {
  const [target, setTarget] = useState<TargetChoice>(initialTarget)
  const [file, setFile] = useState<string>()
  const [report, setReport] = useState<ImportReport>()
  const [committed, setCommitted] = useState<ImportReport>()
  const [busy, setBusy] = useState<string>()
  const [error, setError] = useState<string>()
  const [accountName, setAccountName] = useState("")
  const [nameEdited, setNameEdited] = useState(false)

  /** Runs `action`, showing its failure in terms of the target `choice`. */
  async function run(
    message: string,
    action: () => Promise<void>,
    choice: TargetChoice = target
  ) {
    setError(undefined)
    setBusy(message)
    try {
      await action()
    } catch (caught) {
      setError(errorMessage(caught as Error, choice))
    } finally {
      setBusy(undefined)
    }
  }

  function errorMessage(error: Error, choice: TargetChoice) {
    const account = accounts.find((a) => a.id === choice)
    if (error instanceof CommandError && error.brokers && account) {
      return brokerMismatchMessage(account.name, error.brokers)
    }
    return error.message
  }

  /**
   * Previews `path` into `choice`; with `prefill`, names a new Account after
   * the detected Broker.
   */
  async function preview(choice: TargetChoice, path: string, prefill: boolean) {
    setReport(undefined)
    // A new Account's name does not change the report, so before the user
    // names it, preview with a free placeholder and prefill the name from
    // the detected Broker. The commit checks the real name again.
    const next = await previewImport(
      importTarget(choice, uniqueAccountName("New Account", accounts)),
      path
    )
    if (choice === NEW_ACCOUNT && prefill) {
      setAccountName(uniqueAccountName(next.broker, accounts))
    }
    setReport(next)
  }

  /** Drops Overrides set in the current preview (existing Accounts only). */
  async function dropPendingOverrides() {
    if (report && target !== NEW_ACCOUNT) {
      await cancelImportPreview(importTarget(target, ""))
    }
  }

  const nameProblem =
    target === NEW_ACCOUNT
      ? accountNameProblem(accountName, accounts)
      : undefined

  return {
    target,
    /** The chosen file's path, kept until it is committed or cancelled. */
    file,
    report,
    committed,
    /** What is in progress, e.g. "Reading export…". */
    busy,
    error,
    /** The new Account's name, prefilled from the detected Broker. */
    accountName,
    accountNameProblem: nameProblem,
    /** Overrides can be set in the preview (existing Accounts only). */
    canAssign: overridesAllowed(target),

    setAccountName(name: string) {
      setAccountName(name)
      setNameEdited(true)
    },

    /** Switches the target, re-previewing the chosen file into it. */
    changeTarget(choice: TargetChoice) {
      return run(
        "Reading export…",
        async () => {
          await dropPendingOverrides()
          setTarget(choice)
          setReport(undefined)
          setCommitted(undefined)
          if (file) await preview(choice, file, !nameEdited)
        },
        choice
      )
    },

    /** Previews the export at `path` into the current target. */
    chooseFile(path: string) {
      return run("Reading export…", async () => {
        await dropPendingOverrides()
        setFile(path)
        setCommitted(undefined)
        setNameEdited(false)
        await preview(target, path, true)
      })
    },

    /** Sets an Override on an Unclassified Transaction's rows in the preview. */
    assign(fingerprints: string[], type: OverrideType) {
      if (target === NEW_ACCOUNT || !file) return Promise.resolve()
      return run("Assigning type…", async () => {
        await setOverride(target, fingerprints, type)
        await preview(target, file, false)
      })
    },

    /** Commits the previewed file; a new Account is created with it. */
    commit() {
      if (!file || !report || nameProblem) return Promise.resolve()
      return run("Importing…", async () => {
        const done = await commitImport(importTarget(target, accountName), file)
        setCommitted(done)
        setReport(undefined)
        setFile(undefined)
        await onCommitted?.(done)
      })
    },

    /** Abandons the preview: forgets the file and any Overrides set in it. */
    cancel() {
      return run("Cancelling…", async () => {
        await dropPendingOverrides()
        setReport(undefined)
        setFile(undefined)
      })
    },
  }
}

export type ImportFlow = ReturnType<typeof useImport>
