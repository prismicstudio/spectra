import type { ReactNode } from "react"
import { open } from "@tauri-apps/plugin-dialog"
import { FileUpIcon } from "lucide-react"

import { Button } from "@/components/ui/button"

/** Opens the native file dialog for a broker export; reports the chosen path. */
export function ChooseExportButton({
  onChosen,
  disabled,
  children = "Choose file…",
}: {
  onChosen: (path: string) => void
  disabled?: boolean
  children?: ReactNode
}) {
  async function choose() {
    const path = await open({
      title: "Choose a DEGIRO Account statement",
      multiple: false,
      directory: false,
      filters: [{ name: "CSV export", extensions: ["csv"] }],
    })
    if (path !== null) onChosen(path)
  }

  return (
    <Button onClick={() => void choose()} disabled={disabled}>
      <FileUpIcon />
      {children}
    </Button>
  )
}
