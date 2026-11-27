import { useMemo, useState } from "react"
import { ArrowDownIcon, ArrowUpDownIcon, ArrowUpIcon } from "lucide-react"

import { TableHead } from "@/components/ui/table"
import { cn } from "@/lib/utils"

export type SortValue = string | number | null | undefined

export interface Sort<K extends string> {
  key: K
  direction: "asc" | "desc"
}

/**
 * Client-side ordering of already-computed view models. `accessors` give the
 * value each column sorts by; nulls sort last.
 */
export function useSorted<T, K extends string>(
  rows: T[] | undefined,
  accessors: Record<K, (row: T) => SortValue>,
  initial: Sort<NoInfer<K>>
) {
  const [sort, setSort] = useState<Sort<K>>(initial)
  const sorted = useMemo(() => {
    if (!rows) return rows
    const value = accessors[sort.key]
    const factor = sort.direction === "asc" ? 1 : -1
    return [...rows].sort((a, b) => {
      const x = value(a)
      const y = value(b)
      if (x == null || y == null) return x == null ? (y == null ? 0 : 1) : -1
      if (typeof x === "number" && typeof y === "number") {
        return (x - y) * factor
      }
      return String(x).localeCompare(String(y)) * factor
    })
    // accessors are static per screen
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [rows, sort])
  const toggle = (key: K) =>
    setSort((current) => ({
      key,
      direction:
        current.key === key && current.direction === "asc" ? "desc" : "asc",
    }))
  return { sorted, sort, toggle }
}

export function SortableHead<K extends string>({
  column,
  sort,
  onSort,
  className,
  children,
}: {
  column: K
  sort: Sort<K>
  onSort: (key: K) => void
  className?: string
  children: React.ReactNode
}) {
  const active = sort.key === column
  const Icon = !active
    ? ArrowUpDownIcon
    : sort.direction === "asc"
      ? ArrowUpIcon
      : ArrowDownIcon
  return (
    <TableHead
      className={className}
      aria-sort={
        active
          ? sort.direction === "asc"
            ? "ascending"
            : "descending"
          : "none"
      }
    >
      <button
        type="button"
        onClick={() => onSort(column)}
        className={cn(
          "group/sort inline-flex items-center gap-1 rounded-sm outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/60",
          active && "text-foreground",
          className?.includes("text-right") && "flex-row-reverse"
        )}
      >
        {children}
        <Icon
          aria-hidden
          className={cn(
            "size-3",
            !active &&
              "opacity-0 transition-opacity group-hover/sort:opacity-50 group-focus-visible/sort:opacity-50"
          )}
        />
      </button>
    </TableHead>
  )
}
