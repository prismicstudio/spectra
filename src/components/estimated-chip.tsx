/**
 * Marks a Period Return that rests on days without an exact value: a
 * Holding valued at its trade price, or left out for want of a price.
 */
export function EstimatedChip() {
  return (
    <span
      className="inline-flex h-5 items-center rounded-full bg-tx-unclassified px-2 text-xs font-medium text-tx-unclassified-foreground"
      title="Some days in this period use trade prices or leave a Holding without a price out."
    >
      Estimated
    </span>
  )
}
