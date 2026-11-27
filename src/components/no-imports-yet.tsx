import { FileUpIcon } from "lucide-react"
import { Link } from "react-router"

import { EmptyState } from "@/components/empty-state"
import { Button } from "@/components/ui/button"

/** Shown wherever there is nothing to display until the first Import. */
export function NoImportsYet() {
  return (
    <EmptyState
      icon={FileUpIcon}
      title="Import your first broker export"
      description="Spectra builds your Holdings, Transactions and dividends from your broker's export. Your data stays on this machine."
      action={
        <Button nativeButton={false} render={<Link to="/import" />}>
          Go to Import
        </Button>
      }
    />
  )
}
