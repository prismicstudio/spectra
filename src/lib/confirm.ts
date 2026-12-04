import { ask } from "@tauri-apps/plugin-dialog"

/** Asks the user to confirm a destructive action in a native dialog. */
export function confirmDestructive(
  title: string,
  message: string,
  okLabel: string
) {
  return ask(message, {
    title,
    kind: "warning",
    okLabel,
    cancelLabel: "Cancel",
  })
}
