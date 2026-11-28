/**
 * Whether a view's figures may still change because of market data: a
 * refresh is in flight, or the view's data (loaded at `loadedVersion`) is
 * older than the last refresh and is being reloaded. While it is, a figure
 * the core could not compute (e.g. a new Instrument without a price yet) is
 * pending, not Unknown.
 */
export function awaitingMarketData(
  market: { refreshing: boolean; version: number },
  loadedVersion: number
): boolean {
  return market.refreshing || loadedVersion < market.version
}
