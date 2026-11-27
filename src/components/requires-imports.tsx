import type { ReactNode } from "react"

import { NoImportsYet } from "@/components/no-imports-yet"
import { useImports } from "@/hooks/use-imports"

/** Renders `children` once at least one Import exists, else the first-launch empty state. */
export function RequiresImports({ children }: { children: ReactNode }) {
  const { imports, loadError } = useImports()
  if (loadError) {
    return (
      <p className="p-6 text-sm text-destructive">
        Could not load Imports: {loadError.message}
      </p>
    )
  }
  if (imports === undefined) return null
  return imports.length === 0 ? <NoImportsYet /> : children
}
