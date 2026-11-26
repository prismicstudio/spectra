import { ArrowLeftRightIcon } from "lucide-react"
import { Link } from "react-router"

import { EmptyState } from "@/components/empty-state"
import { Button } from "@/components/ui/button"

/** Placeholder for screens whose view is not built yet, once data exists. */
export function ComingSoon({ title }: { title: string }) {
  return (
    <EmptyState
      icon={ArrowLeftRightIcon}
      title={title}
      description="Your export is imported. This view arrives in a later release; meanwhile your Transactions are ready."
      action={
        <Button nativeButton={false} render={<Link to="/transactions" />}>
          View Transactions
        </Button>
      }
    />
  )
}
