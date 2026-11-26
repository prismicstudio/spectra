import { FileUpIcon } from "lucide-react"
import { Link } from "react-router"

import { EmptyState } from "@/components/empty-state"
import { Button } from "@/components/ui/button"

export function ImportScreen() {
  return (
    <EmptyState
      icon={FileUpIcon}
      title="Import a broker export"
      description="Every Import lands in an Account. Create one for your broker account in Settings; importing a DEGIRO Account export is coming next."
      action={
        <Button
          variant="outline"
          nativeButton={false}
          render={<Link to="/settings" />}
        >
          Manage Accounts
        </Button>
      }
    />
  )
}
