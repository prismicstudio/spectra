import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table"

/**
 * Broker rows exactly as in the export, one table row per Raw Row: a
 * hairline table in monospace, flush with the text around it.
 */
export function RawRowsTable({
  columns,
  rows,
}: {
  columns: string[]
  rows: { key: string | number; cells: string[] }[]
}) {
  return (
    <Table className="text-xs [&_td:first-child]:pl-0 [&_th:first-child]:pl-0">
      <TableHeader>
        <TableRow>
          {columns.map((column, i) => (
            <TableHead key={i} className="h-8 text-xs">
              {column}
            </TableHead>
          ))}
        </TableRow>
      </TableHeader>
      <TableBody>
        {rows.map((row) => (
          <TableRow key={row.key} className="hover:bg-transparent">
            {row.cells.map((cell, i) => (
              <TableCell
                key={i}
                className="py-1.5 font-mono whitespace-nowrap select-text"
              >
                {cell}
              </TableCell>
            ))}
          </TableRow>
        ))}
      </TableBody>
    </Table>
  )
}
