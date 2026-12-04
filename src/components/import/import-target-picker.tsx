import type { Account } from "@/api/accounts"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectSeparator,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { NEW_ACCOUNT, type TargetChoice } from "@/lib/import-target"

/** Picks where an Import goes: one of the Accounts, or "New Account…". */
export function ImportTargetPicker({
  accounts,
  value,
  onChange,
  disabled,
}: {
  accounts: Account[]
  value: TargetChoice
  onChange: (choice: TargetChoice) => void
  disabled?: boolean
}) {
  const items: { label: string; value: TargetChoice }[] = [
    ...accounts.map((a) => ({ label: a.name, value: a.id })),
    { label: "New Account…", value: NEW_ACCOUNT },
  ]
  return (
    <Select<TargetChoice>
      items={items}
      value={value}
      onValueChange={(choice) => {
        if (choice !== null && choice !== value) onChange(choice)
      }}
      disabled={disabled}
    >
      <SelectTrigger className="min-w-48" aria-label="Account">
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {accounts.map((account) => (
          <SelectItem key={account.id} value={account.id}>
            {account.name}
            {account.broker ? (
              <span className="text-muted-foreground">{account.broker}</span>
            ) : null}
          </SelectItem>
        ))}
        {accounts.length > 0 ? <SelectSeparator /> : null}
        <SelectItem value={NEW_ACCOUNT}>New Account…</SelectItem>
      </SelectContent>
    </Select>
  )
}
