import { useEffect, useState } from "react"
import { ArchiveRestoreIcon, ArrowRightIcon } from "lucide-react"
import { useNavigate } from "react-router"

import { BASE_CURRENCIES, getSettings, setBaseCurrency } from "@/api/settings"
import { Wordmark } from "@/components/app-shell"
import { ExportHelp } from "@/components/import/export-help"
import { ImportFileRow } from "@/components/import/import-file-row"
import { ImportPreview } from "@/components/import/import-preview"
import { ErrorMessage } from "@/components/status-message"
import { TitleBar } from "@/components/title-bar"
import { Button } from "@/components/ui/button"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { reloadAccounts } from "@/hooks/use-accounts"
import { useImport, type ImportFlow } from "@/hooks/use-import"
import { invalidate, refresh } from "@/hooks/use-market-data"
import { NEW_ACCOUNT } from "@/lib/import-target"
import { initialBaseCurrency } from "@/lib/locale-currency"
import { restoreFromBackup } from "@/lib/restore-backup"
import { cn } from "@/lib/utils"

const currencyItems = BASE_CURRENCIES.map((c) => ({ label: c, value: c }))

type Step = "welcome" | "import"

/**
 * The first-launch flow, shown instead of the app shell while there is no
 * Account (see `OnboardingGate`): Base Currency, then the first Import into
 * a new Account. There is no skip; the only other way out is restoring a
 * backup. Nothing but the Base Currency is stored before the commit.
 *
 * Leaving it is up to the gate: once the Account list is non-empty the
 * shell replaces it, so both exits first go to the Dashboard's route.
 */
export function Onboarding() {
  const [step, setStep] = useState<Step>("welcome")
  const navigate = useNavigate()
  // There are no Accounts yet: the Import always creates one.
  const flow = useImport({
    initialTarget: NEW_ACCOUNT,
    onCommitted: async () => {
      // The new Instruments have no prices yet. Start fetching them before
      // the Dashboard opens, so it shows them as loading, not Unknown.
      void refresh(true)
      await enterApp()
    },
  })

  /**
   * Shows the Dashboard once the Account list (reloaded here) has Accounts;
   * resolves to whether it has.
   */
  async function enterApp() {
    void navigate("/", { replace: true })
    invalidate()
    const accounts = await reloadAccounts()
    return (accounts?.length ?? 0) > 0
  }

  /**
   * After a restore: as on launch, offers the core a refresh (the backup's
   * prices may be days old), then enters the app.
   */
  function enterRestored() {
    void refresh(false)
    return enterApp()
  }

  return (
    <div className="flex h-full flex-col bg-canvas text-foreground [--titlebar-height:--spacing(12)]">
      <TitleBar>
        <Wordmark />
      </TitleBar>
      <main className="flex min-h-0 flex-1 flex-col px-(--spacing(2)) pb-(--spacing(2))">
        <div className="flex min-h-0 flex-1 flex-col overflow-y-auto rounded-xl border bg-background shadow-xs">
          <StepIndicator
            current={step === "welcome" ? 0 : flow.report ? 2 : 1}
          />
          <div className="flex-1">
            {step === "welcome" ? (
              <WelcomeStep onDone={() => setStep("import")} />
            ) : (
              <FirstImportStep flow={flow} onBack={() => setStep("welcome")} />
            )}
          </div>
          <RestoreFooter onRestored={enterRestored} />
        </div>
      </main>
    </div>
  )
}

const STEPS = ["Welcome", "Choose export", "Preview", "Dashboard"] as const

/** The steps, `current` (an index of `STEPS`) highlighted. Committing leaves. */
function StepIndicator({ current }: { current: number }) {
  return (
    <ol
      aria-label="Onboarding steps"
      className="flex flex-wrap items-center gap-x-6 gap-y-2 border-b px-sheet py-3 text-[13px]"
    >
      {STEPS.map((label, i) => (
        <li
          key={label}
          aria-current={i === current ? "step" : undefined}
          className={cn(
            "flex items-center gap-2 text-muted-foreground",
            i === current && "font-medium text-foreground"
          )}
        >
          <span
            aria-hidden
            className={cn(
              "flex size-5 items-center justify-center rounded-full bg-secondary text-[11px]",
              i === current && "bg-primary text-primary-foreground"
            )}
          >
            {i + 1}
          </span>
          {label}
        </li>
      ))}
    </ol>
  )
}

/**
 * Welcome, and the Base Currency: the user's own if they chose one before
 * (e.g. they deleted their last Account), else preselected from the system
 * time zone (where the user lives), then its locale.
 */
function WelcomeStep({ onDone }: { onDone: () => void }) {
  const [currency, setCurrency] = useState<string>()
  const [pending, setPending] = useState(false)
  const [error, setError] = useState<string>()

  useEffect(() => {
    const system = {
      timeZone: Intl.DateTimeFormat().resolvedOptions().timeZone,
      locales: navigator.languages ?? [navigator.language],
    }
    let current = true
    getSettings()
      .catch(() => undefined)
      .then((settings) => {
        if (current) setCurrency(initialBaseCurrency(settings, system))
      })
    return () => {
      current = false
    }
  }, [])

  async function next() {
    if (currency === undefined) return
    setPending(true)
    setError(undefined)
    try {
      await setBaseCurrency(currency)
      onDone()
    } catch (caught) {
      setError((caught as Error).message)
    } finally {
      setPending(false)
    }
  }

  return (
    <section className="mx-auto flex max-w-xl flex-col px-sheet py-16">
      <h1 className="text-2xl font-semibold tracking-tight">
        Welcome to Spectra
      </h1>
      <p className="mt-2 text-[14px] leading-relaxed text-pretty text-muted-foreground">
        Spectra builds your Portfolio from your broker's exports, entirely on
        this computer. Start by choosing the currency you think in; you can
        change it later in Settings.
      </p>
      <div className="mt-8 flex flex-col gap-1.5">
        <span className="text-[13px] font-medium">Base Currency</span>
        <Select
          items={currencyItems}
          value={currency ?? null}
          onValueChange={(value) => {
            if (value !== null) setCurrency(value)
          }}
          disabled={pending || currency === undefined}
        >
          <SelectTrigger className="w-28" aria-label="Base Currency">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {currencyItems.map((item) => (
              <SelectItem key={item.value} value={item.value}>
                {item.label}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
        <p className="text-[12.5px] text-muted-foreground">
          Holdings and Dividends are reported in it, converted at ECB reference
          rates.
        </p>
      </div>
      <div className="mt-8">
        <Button
          onClick={() => void next()}
          disabled={pending || currency === undefined}
        >
          Continue
          <ArrowRightIcon />
        </Button>
      </div>
      {error ? <ErrorMessage className="mt-3">{error}</ErrorMessage> : null}
    </section>
  )
}

/** Choose the export, preview it into a new Account named after its Broker, commit. */
function FirstImportStep({
  flow,
  onBack,
}: {
  flow: ImportFlow
  onBack: () => void
}) {
  return (
    <div className="grid xl:grid-cols-[minmax(0,1fr)_320px]">
      <div className="min-w-0">
        <section className="px-sheet pt-8 pb-7">
          <h2 className="text-[17px] font-semibold tracking-tight">
            Import your first broker export
          </h2>
          <p className="mt-1.5 max-w-xl text-[13.5px] leading-relaxed text-pretty text-muted-foreground">
            Choose the export file. You will see a preview and name the Account
            before anything is saved.
          </p>
          <ImportFileRow flow={flow}>
            <Button
              variant="ghost"
              onClick={onBack}
              disabled={flow.busy !== undefined}
            >
              Back
            </Button>
          </ImportFileRow>
        </section>

        <ImportPreview flow={flow} />
      </div>

      <ExportHelp className="border-t px-sheet py-section-lg xl:border-t-0 xl:border-l" />
    </div>
  )
}

/** Restoring a backup instead, e.g. when moving from another computer. */
function RestoreFooter({
  onRestored,
}: {
  /** Resolves to whether the restored data has Accounts. */
  onRestored: () => Promise<boolean>
}) {
  const [pending, setPending] = useState(false)
  const [status, setStatus] = useState<string>()
  const [error, setError] = useState<string>()

  async function restore() {
    setPending(true)
    setStatus(undefined)
    setError(undefined)
    try {
      if (!(await restoreFromBackup())) return
      if (!(await onRestored())) {
        setStatus("The backup has no Accounts. Import an export to start.")
      }
    } catch (caught) {
      setError((caught as Error).message)
    } finally {
      setPending(false)
    }
  }

  return (
    <footer className="flex flex-wrap items-center gap-3 border-t px-sheet py-4">
      <span className="text-[13px] text-muted-foreground">
        Moving from another computer?
      </span>
      <Button
        variant="outline"
        size="sm"
        onClick={() => void restore()}
        disabled={pending}
      >
        <ArchiveRestoreIcon />
        Restore from backup
      </Button>
      {status ? (
        <p role="status" className="text-[13px] text-muted-foreground">
          {status}
        </p>
      ) : null}
      {error ? <ErrorMessage>{error}</ErrorMessage> : null}
    </footer>
  )
}
