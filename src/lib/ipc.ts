import { invoke, type InvokeArgs } from "@tauri-apps/api/core"
import { z } from "zod"

/** Mirrors `CommandError` in `src-tauri/src/commands.rs`. */
const CommandErrorSchema = z.object({
  kind: z.enum([
    "invalid",
    "notFound",
    "conflict",
    "brokerMismatch",
    "internal",
  ]),
  message: z.string(),
  /** Set for a Broker mismatch: the Account's and the export's Broker. */
  brokers: z.object({ account: z.string(), file: z.string() }).optional(),
})

export type CommandErrorKind = z.infer<typeof CommandErrorSchema>["kind"]
export type MismatchedBrokers = NonNullable<
  z.infer<typeof CommandErrorSchema>["brokers"]
>

/** A command rejected by the core, with a message fit to show the user. */
export class CommandError extends Error {
  readonly kind: CommandErrorKind
  readonly brokers: MismatchedBrokers | undefined

  constructor(
    kind: CommandErrorKind,
    message: string,
    brokers?: MismatchedBrokers
  ) {
    super(message)
    this.name = "CommandError"
    this.kind = kind
    this.brokers = brokers
  }
}

/** The {@link CommandError} for whatever a Tauri command rejected with. */
export function toCommandError(error: unknown): CommandError {
  const parsed = CommandErrorSchema.safeParse(error)
  if (parsed.success) {
    const { kind, message, brokers } = parsed.data
    return new CommandError(kind, message, brokers)
  }
  return new CommandError("internal", String(error))
}

/**
 * Calls a Tauri command and validates its result against `schema`.
 * Every call into Rust goes through here: view models are never trusted
 * unvalidated, and rejections always surface as {@link CommandError}.
 */
export async function command<S extends z.ZodType>(
  name: string,
  schema: S,
  args?: InvokeArgs
): Promise<z.infer<S>> {
  let result: unknown
  try {
    result = await invoke(name, args)
  } catch (error) {
    throw toCommandError(error)
  }
  return schema.parse(result)
}
