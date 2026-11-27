import type { ReactNode } from "react"

import { NoImportsYet } from "@/components/no-imports-yet"
import { ErrorMessage } from "@/components/status-message"
import { useImports } from "@/hooks/use-imports"

/** Renders `children` once at least one Import exists, else the first-launch empty state. */
export function RequiresImports({ children }: { children: ReactNode }) {
  const { imports, loadError } = useImports()
  if (loadError) {
    return (
      <ErrorMessage detail={loadError.message} className="p-6">
        Could not load Imports.
      </ErrorMessage>
    )
  }
  if (imports === undefined) return null
  return imports.length === 0 ? <NoImportsYet /> : children
}
