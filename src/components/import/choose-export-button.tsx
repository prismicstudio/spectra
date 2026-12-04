import { open } from "@tauri-apps/plugin-dialog"
import { FileUpIcon } from "lucide-react"

import { Button } from "@/components/ui/button"

/** Opens the native file dialog for a broker export; reports the chosen path. */
export function ChooseExportButton({
  onChosen,
  disabled,
}: {
  onChosen: (path: string) => void
  disabled?: boolean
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
      Choose file…
    </Button>
  )
}
