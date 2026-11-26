import { useState, type FormEvent, type ReactNode } from "react"
import { CheckIcon, PencilIcon, XIcon } from "lucide-react"

import type { Account } from "@/api/accounts"
import { Button } from "@/components/ui/button"
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import { Input } from "@/components/ui/input"
import { useAccounts } from "@/hooks/use-accounts"

export function SettingsScreen() {
  return (
    <div className="flex flex-col gap-6 p-4 lg:p-6">
      <AccountsCard />
    </div>
  )
}

function AccountsCard() {
  const { accounts, loadError, create, rename } = useAccounts()

  return (
    <Card>
      <CardHeader>
        <CardTitle>Accounts</CardTitle>
        <CardDescription>
          One Account per broker account. Every Import lands in an Account, and
          all Accounts together make up your Portfolio.
        </CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-4">
        {loadError ? (
          <ErrorText>Could not load Accounts: {loadError.message}</ErrorText>
        ) : accounts === undefined ? null : accounts.length === 0 ? (
          <p className="text-sm text-muted-foreground">No Accounts yet.</p>
        ) : (
          <ul className="divide-y rounded-lg border">
            {accounts.map((account) => (
              <AccountRow
                key={account.id}
                account={account}
                onRename={rename}
              />
            ))}
          </ul>
        )}
        <NameForm
          submitLabel="Create Account"
          placeholder="Account name, e.g. DEGIRO"
          onSubmit={create}
        />
      </CardContent>
    </Card>
  )
}

function AccountRow({
  account,
  onRename,
}: {
  account: Account
  onRename: (id: Account["id"], name: string) => Promise<void>
}) {
  const [editing, setEditing] = useState(false)

  return (
    <li className="flex min-h-12 items-center gap-2 px-3 py-2">
      {editing ? (
        <NameForm
          initialName={account.name}
          submitLabel="Save"
          onSubmit={async (name) => {
            await onRename(account.id, name)
            setEditing(false)
          }}
          onCancel={() => setEditing(false)}
        />
      ) : (
        <>
          <span className="flex-1 text-sm">{account.name}</span>
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label={`Rename ${account.name}`}
            onClick={() => setEditing(true)}
          >
            <PencilIcon />
          </Button>
        </>
      )}
    </li>
  )
}

/** A single-name form; shows the core's rejection message inline. */
function NameForm({
  initialName = "",
  placeholder,
  submitLabel,
  onSubmit,
  onCancel,
}: {
  initialName?: string
  placeholder?: string
  submitLabel: string
  onSubmit: (name: string) => Promise<void>
  onCancel?: () => void
}) {
  const [name, setName] = useState(initialName)
  const [error, setError] = useState<string>()
  const [pending, setPending] = useState(false)

  async function handleSubmit(event: FormEvent) {
    event.preventDefault()
    setPending(true)
    try {
      await onSubmit(name)
      setName(initialName)
      setError(undefined)
    } catch (caught) {
      setError((caught as Error).message)
    } finally {
      setPending(false)
    }
  }

  return (
    <form onSubmit={handleSubmit} className="flex flex-1 flex-col gap-1">
      <div className="flex gap-2">
        <Input
          value={name}
          onChange={(event) => setName(event.target.value)}
          placeholder={placeholder}
          aria-label="Account name"
          aria-invalid={error !== undefined}
          autoFocus={onCancel !== undefined}
        />
        <Button type="submit" disabled={pending || !name.trim()}>
          {onCancel ? <CheckIcon /> : null}
          {submitLabel}
        </Button>
        {onCancel ? (
          <Button type="button" variant="ghost" onClick={onCancel}>
            <XIcon />
            Cancel
          </Button>
        ) : null}
      </div>
      {error ? <ErrorText>{error}</ErrorText> : null}
    </form>
  )
}

function ErrorText({ children }: { children: ReactNode }) {
  return <p className="text-sm text-destructive">{children}</p>
}
