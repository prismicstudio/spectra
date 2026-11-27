import { StrictMode } from "react"
import { createRoot } from "react-dom/client"

import "@/index.css"
import App from "@/App"
import { ExternalLinkGuard } from "@/components/external-link-guard"
import { ThemeProvider } from "@/components/theme-provider"
import { coreUi } from "@/screens"
import { createRegistry, type UiContribution } from "./registry"

/**
 * Mounts Spectra with core's UI plus `extensions` (ADR 0005). The open-source
 * entry passes none; a separate app passes its Extensions' contributions.
 */
export function renderSpectra(extensions: readonly UiContribution[]) {
  const registry = createRegistry([coreUi, ...extensions])
  createRoot(document.getElementById("root")!).render(
    <StrictMode>
      <ThemeProvider>
        <ExternalLinkGuard />
        <div data-ui-scroll-container>
          <App registry={registry} />
        </div>
      </ThemeProvider>
    </StrictMode>
  )
}
