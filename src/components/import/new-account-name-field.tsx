import { useId } from "react"

import { Input } from "@/components/ui/input"

/** The name of the Account an Import creates, prefilled from its Broker. */
export function NewAccountNameField({
  value,
  onChange,
  problem,
  disabled,
}: {
  value: string
  onChange: (name: string) => void
  /** Why the name cannot be used, shown under the field. */
  problem?: string
  disabled?: boolean
}) {
  const id = useId()
  return (
    <div className="flex max-w-sm flex-col gap-1.5">
      <label htmlFor={id} className="text-[13px] font-medium">
        New Account name
      </label>
      <Input
        id={id}
        value={value}
        onChange={(event) => onChange(event.target.value)}
        aria-invalid={problem ? true : undefined}
        aria-describedby={`${id}-hint`}
        disabled={disabled}
      />
      <p
        id={`${id}-hint`}
        className={
          problem
            ? "text-[12.5px] text-destructive"
            : "text-[12.5px] text-muted-foreground"
        }
      >
        {problem ??
          "The Account is created when you import, with this export's Broker."}
      </p>
    </div>
  )
}
