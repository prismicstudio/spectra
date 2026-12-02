/**
 * A market-data refresh requested while another one runs: a plain refresh
 * (`force` for a manual one), or a command that ends in a forced refresh
 * (e.g. a Listing override).
 */
export type RefreshRequest<C> = { force: boolean } | { command: C }

/** The requests waiting for the running refresh to finish, coalesced. */
export interface QueuedRefresh<C> {
  force: boolean
  commands: C[]
}

/** One step of running a queued refresh. */
export type RefreshRun<C> = { refresh: boolean } | { command: C }

/** Adds `request` to what runs once the current refresh finished. */
export function enqueue<C>(
  queued: QueuedRefresh<C> | undefined,
  request: RefreshRequest<C>
): QueuedRefresh<C> {
  const { force, commands } = queued ?? { force: false, commands: [] }
  return "command" in request
    ? { force, commands: [...commands, request.command] }
    : { force: force || request.force, commands }
}

/**
 * What a queued refresh runs: every command in order, whose forced refresh
 * also covers the plain requests; otherwise one refresh, forced if any
 * request was.
 */
export function runsOf<C>(queued: QueuedRefresh<C>): RefreshRun<C>[] {
  return queued.commands.length > 0
    ? queued.commands.map((command) => ({ command }))
    : [{ refresh: queued.force }]
}
