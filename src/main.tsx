import { renderSpectra } from "@/app/render"
import { installMockIpc } from "@/prototype/design-variants"

// PROTOTYPE (throwaway): fake core data when running outside Tauri.
installMockIpc()

// The open-source app registers no Extensions.
renderSpectra([])
