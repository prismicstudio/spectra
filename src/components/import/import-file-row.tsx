import type { ReactNode } from "react"
import { FileTextIcon } from "lucide-react"

import { ChooseExportButton } from "@/components/import/choose-export-button"
import { ErrorMessage, LoadingMessage } from "@/components/status-message"
import type { ImportFlow } from "@/hooks/use-import"

/**
 * The import flow's file step: `children` (e.g. the target picker), the file
 * button, the chosen file while it has no preview, progress, and why the last
 * step failed.
 */
export function ImportFileRow({
  flow,
  children,
}: {
  flow: ImportFlow
  children?: ReactNode
}) {
  const busy = flow.busy !== undefined
  return (
    <>
      <div className="mt-5 flex flex-wrap items-center gap-2">
        {children}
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
        <ErrorMessage
          className="mt-3"
          detail={
            flow.brokerMismatch
              ? "Pick another Account, or New Account…, above: the chosen file stays selected."
              : undefined
          }
        >
          {flow.error}
        </ErrorMessage>
      ) : null}
    </>
  )
}

/** The file name of `path`, on any platform. */
function fileName(path: string) {
  return path.split(/[\\/]/).pop() ?? path
}
