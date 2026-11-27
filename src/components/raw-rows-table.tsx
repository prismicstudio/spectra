import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table"

/** Broker rows exactly as in the export, one table row per Raw Row. */
export function RawRowsTable({
  columns,
  rows,
}: {
  columns: string[]
  rows: { key: string | number; cells: string[] }[]
}) {
  return (
    <div className="overflow-x-auto rounded-lg border">
      <Table className="text-xs">
        <TableHeader className="bg-muted">
          <TableRow>
            {columns.map((column, i) => (
              <TableHead key={i} className="whitespace-nowrap">
                {column}
              </TableHead>
            ))}
          </TableRow>
        </TableHeader>
        <TableBody>
          {rows.map((row) => (
            <TableRow key={row.key}>
              {row.cells.map((cell, i) => (
                <TableCell key={i} className="font-mono whitespace-nowrap">
                  {cell}
                </TableCell>
              ))}
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </div>
  )
}
