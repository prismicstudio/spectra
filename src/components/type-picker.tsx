import type { ReactNode } from "react"

import { transactionTypeLabels, type TransactionType } from "@/api/transactions"
import { TransactionTypeChip } from "@/components/transaction-type-chip"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"

export type OverrideType = Exclude<TransactionType, "unclassified">

const overrideTypes = (
  Object.keys(transactionTypeLabels) as TransactionType[]
).filter((t): t is OverrideType => t !== "unclassified")

/** Picks the Transaction Type of an Override. */
export function TypePicker({
  value,
  onChange,
  disabled,
  placeholder = "Assign type…",
}: {
  value: OverrideType | null
  onChange: (type: OverrideType) => void
  disabled?: boolean
  placeholder?: ReactNode
}) {
  return (
    <Select
      items={overrideTypes.map((t) => ({
        label: transactionTypeLabels[t],
        value: t,
      }))}
      value={value}
      onValueChange={(type) => {
        if (type !== null) onChange(type)
      }}
      disabled={disabled}
    >
      <SelectTrigger
        size="sm"
        className="min-w-40"
        aria-label="Transaction Type"
      >
        <SelectValue>
          {(type: OverrideType | null) =>
            type ? <TransactionTypeChip type={type} /> : placeholder
          }
        </SelectValue>
      </SelectTrigger>
      <SelectContent>
        {overrideTypes.map((type) => (
          <SelectItem key={type} value={type}>
            <TransactionTypeChip type={type} />
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  )
}
