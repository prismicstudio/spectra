import { useRef, useState } from "react"

import { checkAccountName } from "@/api/accounts"
import {
  cancelImportPreview,
  commitImport,
  previewImport,
  type ImportReport,
} from "@/api/imports"
import { setOverride } from "@/api/overrides"
import type { OverrideType } from "@/components/type-picker"
import {
  importTarget,
  overridesAllowed,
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
 *
 * A new Account's name is the core's business: the preview suggests one
 * after the detected Broker, and the core checks the name the user types.
 */
export function useImport({
  initialTarget,
  onCommitted,
}: {
  initialTarget: TargetChoice
  /** After a commit, e.g. to reload the Accounts or leave the flow. */
  onCommitted?: (report: ImportReport) => void | Promise<void>
}) {
  const [target, setTarget] = useState<TargetChoice>(initialTarget)
  const [file, setFile] = useState<string>()
  const [report, setReport] = useState<ImportReport>()
  const [committed, setCommitted] = useState<ImportReport>()
  const [busy, setBusy] = useState<string>()
  const [error, setError] = useState<Error>()
  const [accountName, setAccountName] = useState("")
  const [nameEdited, setNameEdited] = useState(false)
  const [nameProblem, setNameProblem] = useState<string>()
  const nameCheck = useRef(0)

  /** An existing Account: it stores Overrides, and needs no name. */
  const existingAccount = overridesAllowed(target)

  async function run(message: string, action: () => Promise<void>) {
    setError(undefined)
    setBusy(message)
    try {
      await action()
    } catch (caught) {
      setError(caught as Error)
    } finally {
      setBusy(undefined)
    }
  }

  /**
   * Previews `path` into `choice`; with `prefill`, takes the new Account's
   * name the core suggests.
   */
  async function preview(choice: TargetChoice, path: string, prefill: boolean) {
    setReport(undefined)
    const next = await previewImport(importTarget(choice), path)
    if (prefill && next.suggestedAccountName !== null) {
      nameCheck.current++
      setAccountName(next.suggestedAccountName)
      setNameProblem(undefined)
    }
    setReport(next)
  }

  /** Asks the core whether `name` can name the new Account. */
  async function checkName(name: string) {
    const check = ++nameCheck.current
    let problem: string | undefined
    try {
      await checkAccountName(name)
    } catch (caught) {
      problem = (caught as Error).message
    }
    if (check === nameCheck.current) setNameProblem(problem)
  }

  /** Drops Overrides set in the current preview (existing Accounts only). */
  async function dropPendingOverrides() {
    if (report && existingAccount) {
      await cancelImportPreview(importTarget(target))
    }
  }

  const accountNameProblem = existingAccount ? undefined : nameProblem

  return {
    target,
    /** The chosen file's path, kept until it is committed or cancelled. */
    file,
    report,
    committed,
    /** What is in progress, e.g. "Reading export…". */
    busy,
    /** Why the last step failed, in the core's words. */
    error: error?.message,
    /** The file is another Broker's than the target Account's. */
    brokerMismatch:
      error instanceof CommandError && error.kind === "brokerMismatch",
    /** The new Account's name, prefilled with the core's suggestion. */
    accountName,
    accountNameProblem,
    /** Overrides can be set in the preview (existing Accounts only). */
    canAssign: existingAccount,

    setAccountName(name: string) {
      setAccountName(name)
      setNameEdited(true)
      void checkName(name)
    },

    /** Switches the target, re-previewing the chosen file into it. */
    changeTarget(choice: TargetChoice) {
      return run("Reading export…", async () => {
        await dropPendingOverrides()
        setTarget(choice)
        setReport(undefined)
        setCommitted(undefined)
        if (file) await preview(choice, file, !nameEdited)
      })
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
      if (!existingAccount || !file) return Promise.resolve()
      return run("Assigning type…", async () => {
        await setOverride(target, fingerprints, type)
        await preview(target, file, false)
      })
    },

    /** Commits the previewed file; a new Account is created with it. */
    commit() {
      if (!file || !report || accountNameProblem) return Promise.resolve()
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
