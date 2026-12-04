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
})

export type CommandErrorKind = z.infer<typeof CommandErrorSchema>["kind"]

/** A command rejected by the core, with a message fit to show the user. */
export class CommandError extends Error {
  readonly kind: CommandErrorKind

  constructor(kind: CommandErrorKind, message: string) {
    super(message)
    this.name = "CommandError"
    this.kind = kind
  }
}

/** The {@link CommandError} for whatever a Tauri command rejected with. */
export function toCommandError(error: unknown): CommandError {
  const parsed = CommandErrorSchema.safeParse(error)
  if (parsed.success) {
    const { kind, message } = parsed.data
    return new CommandError(kind, message)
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
