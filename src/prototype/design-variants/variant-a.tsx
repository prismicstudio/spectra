/**
 * PROTOTYPE (throwaway) · Variant A "Spectrum".
 *
 * Flat sidebar on a cool canvas, content on one raised white sheet. The
 * memorable element is the spectrum bar: the whole allocation as one
 * stacked bar right under the Portfolio value. Everything else is quiet:
 * hairline sections and label/value rows instead of a card grid.
 */
import { useState, type ReactNode } from "react"
import { NavLink, useMatch } from "react-router"
import { Area, AreaChart, CartesianGrid, Line, XAxis, YAxis } from "recharts"

import type { AllocationDimension } from "@/api/allocation"
import { href, type NavItem, type Registry } from "@/app/registry"
import {
  ChartContainer,
  ChartTooltip,
  ChartTooltipContent,
} from "@/components/ui/chart"
import { cn } from "@/lib/utils"
import {
  DIMENSIONS,
  formatDate,
  money,
  pct,
  RANGES,
  signedMoney,
  sliceLabel,
  tone,
  useAllocation,
  useHistory,
  useSummary,
  type Range,
} from "./data"

/** Ordered like light through a prism; largest slice gets the first hue. */
const SPECTRUM = [
  "oklch(0.55 0.17 268)",
  "oklch(0.62 0.13 230)",
  "oklch(0.68 0.11 195)",
  "oklch(0.72 0.13 155)",
  "oklch(0.80 0.13 110)",
  "oklch(0.78 0.14 75)",
  "oklch(0.68 0.16 45)",
  "oklch(0.60 0.17 20)",
]

function Prism() {
  return (
    <span className="flex h-4 items-end gap-[2px]" aria-hidden>
      {SPECTRUM.slice(0, 6).map((c, i) => (
        <span
          key={c}
          className="w-[3px] rounded-full"
          style={{ background: c, height: `${55 + ((i * 37) % 45)}%` }}
        />
      ))}
    </span>
  )
}

export function ShellA({
  registry,
  children,
}: {
  registry: Registry
  children: ReactNode
}) {
  return (
    <div className="flex h-svh bg-(--canvas) text-foreground">
      <aside className="flex w-56 shrink-0 flex-col px-3 py-4">
        <div className="mb-6 flex items-center gap-2.5 px-2">
          <Prism />
          <span className="text-[15px] font-semibold tracking-tight">
            Spectra
          </span>
        </div>
        <Nav items={registry.navigation("main")} />
        <div className="mt-auto">
          <Nav items={registry.navigation("footer")} />
        </div>
      </aside>
      <main className="min-w-0 flex-1 py-2 pr-2">
        <div className="flex h-full flex-col overflow-hidden rounded-xl border bg-background shadow-[0_1px_2px_rgba(22,24,29,0.04)]">
          {children}
        </div>
      </main>
    </div>
  )
}

function Nav({ items }: { items: NavItem[] }) {
  return (
    <nav className="flex flex-col gap-0.5">
      {items.map((item) => (
        <NavRow key={item.path} item={item} />
      ))}
    </nav>
  )
}

function NavRow({ item }: { item: NavItem }) {
  const to = href(item.path)
  const active = useMatch({ path: to, end: item.path === "" }) !== null
  return (
    <NavLink
      to={to}
      end
      className={cn(
        "flex h-8 items-center gap-2.5 rounded-md px-2 text-[13.5px] text-sidebar-foreground transition-colors hover:bg-sidebar-accent",
        active &&
          "bg-background font-medium text-foreground shadow-[0_0_0_1px_var(--border)] hover:bg-background"
      )}
    >
      <item.icon
        className={cn("size-4", active ? "text-primary" : "opacity-70")}
      />
      {item.title}
    </NavLink>
  )
}

export function HeaderA({ title }: { title: string }) {
  return (
    <header className="flex h-12 shrink-0 items-center border-b px-6">
      <h1 className="text-[14px] font-medium">{title}</h1>
    </header>
  )
}

export function DashboardA() {
  const { data: summary } = useSummary()
  if (!summary) return null
  const r = summary.totalReturn
  return (
    <div className="min-h-0 flex-1 overflow-auto">
      <section className="px-8 pt-8 pb-7">
        <p className="text-[13px] text-muted-foreground">Portfolio value</p>
        <div className="mt-1 flex flex-wrap items-baseline gap-x-4 gap-y-1">
          <span className="text-[44px] leading-none font-semibold tracking-[-0.03em]">
            {money(summary.value?.amount, summary.baseCurrency)}
          </span>
          <span
            className={cn("text-[15px] font-medium", tone(r.total?.amount))}
          >
            {signedMoney(r.total?.amount, summary.baseCurrency)} (
            {pct(r.totalPct, true)})
          </span>
          <span className="text-[13px] text-muted-foreground">
            since your first deposit
          </span>
        </div>
        <SpectrumBar />
      </section>

      <div className="grid border-t lg:grid-cols-[minmax(0,1fr)_340px]">
        <section className="px-8 py-6 lg:border-r">
          <ValueChart />
        </section>
        <aside className="flex flex-col gap-8 px-8 py-6">
          <Facts title="Return">
            <Fact
              label="Unrealized P/L"
              value={signedMoney(r.unrealizedPl?.amount)}
              toneOf={r.unrealizedPl?.amount}
            />
            <Fact
              label="Realized P/L"
              value={signedMoney(r.realizedPl?.amount)}
              toneOf={r.realizedPl?.amount}
            />
            <Fact
              label="Net Dividends"
              value={signedMoney(r.netDividends?.amount)}
              toneOf={r.netDividends?.amount}
            />
            <Fact
              label="Interest"
              value={signedMoney(r.interest?.amount)}
              toneOf={r.interest?.amount}
            />
            <Fact
              label="Fees"
              value={signedMoney(r.fees ? -Number(r.fees.amount) : null)}
            />
            <Fact
              label="Total"
              value={signedMoney(r.total?.amount)}
              toneOf={r.total?.amount}
              strong
            />
          </Facts>
          <Facts title="Capital">
            <Fact
              label="Net invested"
              value={money(summary.netInvested?.amount)}
            />
            <Fact
              label="Holdings"
              value={money(summary.holdingsValue?.amount)}
            />
            {summary.cash.map((c) => (
              <Fact
                key={c.balance.currency}
                label={`Cash ${c.balance.currency}`}
                value={money(c.balance.amount, c.balance.currency)}
              />
            ))}
            <Fact
              label={`Net Dividends ${new Date().getFullYear()}`}
              value={money(summary.netDividendsThisYear?.amount)}
            />
          </Facts>
        </aside>
      </div>
    </div>
  )
}

function SpectrumBar() {
  const [dimension, setDimension] = useState<AllocationDimension>("holding")
  const [hover, setHover] = useState<number | null>(null)
  const data = useAllocation(dimension)

  return (
    <div className="mt-8">
      <div className="mb-3 flex items-center gap-4 text-[13px]">
        <span className="text-muted-foreground">Allocation by</span>
        <div className="flex gap-1" role="tablist">
          {DIMENSIONS.map((d) => (
            <button
              key={d.value}
              role="tab"
              aria-selected={d.value === dimension}
              onClick={() => setDimension(d.value)}
              className={cn(
                "h-7 rounded-md px-2.5 text-muted-foreground transition-colors hover:text-foreground",
                d.value === dimension &&
                  "bg-secondary font-medium text-foreground"
              )}
            >
              {d.label}
            </button>
          ))}
        </div>
      </div>
      <div
        className="flex h-3.5 w-full gap-[3px]"
        onMouseLeave={() => setHover(null)}
      >
        {data?.slices.map((s, i) => (
          <span
            key={s.key ?? "unknown"}
            onMouseEnter={() => setHover(i)}
            className="h-full rounded-[3px] transition-opacity first:rounded-l-full last:rounded-r-full"
            style={{
              flexGrow: Number(s.percent),
              flexBasis: 0,
              background:
                s.key === null
                  ? "var(--muted-foreground)"
                  : SPECTRUM[i % SPECTRUM.length],
              opacity: hover === null || hover === i ? 1 : 0.25,
            }}
          />
        ))}
      </div>
      <ul className="mt-4 grid grid-cols-[repeat(auto-fill,minmax(220px,1fr))] gap-x-6 gap-y-2 text-[13px]">
        {data?.slices.map((s, i) => (
          <li
            key={s.key ?? "unknown"}
            onMouseEnter={() => setHover(i)}
            onMouseLeave={() => setHover(null)}
            className={cn(
              "flex items-center gap-2 transition-opacity",
              hover !== null && hover !== i && "opacity-40"
            )}
          >
            <span
              className="size-2 shrink-0 rounded-full"
              style={{ background: SPECTRUM[i % SPECTRUM.length] }}
            />
            <span className="min-w-0 flex-1 truncate">
              {sliceLabel(dimension, s.key, s.label)}
            </span>
            <span className="text-muted-foreground">{pct(s.percent)}</span>
          </li>
        ))}
      </ul>
    </div>
  )
}

function ValueChart() {
  const [range, setRange] = useState<Range>("1Y")
  const { rows, baseCurrency } = useHistory(range)
  return (
    <>
      <div className="mb-4 flex items-center justify-between gap-4">
        <div>
          <h2 className="text-[14px] font-medium">Value and net invested</h2>
          <p className="text-[13px] text-muted-foreground">
            Daily, in {baseCurrency}
          </p>
        </div>
        <div className="flex rounded-md bg-secondary p-0.5 text-[12.5px]">
          {RANGES.map((r) => (
            <button
              key={r}
              onClick={() => setRange(r)}
              className={cn(
                "h-6 rounded-[5px] px-2.5 text-muted-foreground",
                r === range &&
                  "bg-background font-medium text-foreground shadow-[0_0_0_1px_var(--border)]"
              )}
            >
              {r}
            </button>
          ))}
        </div>
      </div>
      <ChartContainer
        config={{
          value: { label: "Portfolio value", color: "var(--chart-1)" },
          netInvested: { label: "Net invested", color: "var(--chart-2)" },
        }}
        className="aspect-auto h-72 w-full"
      >
        <AreaChart data={rows} margin={{ left: 0, right: 0, top: 8 }}>
          <defs>
            <linearGradient id="a-fill" x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stopColor="var(--chart-1)" stopOpacity={0.18} />
              <stop offset="100%" stopColor="var(--chart-1)" stopOpacity={0} />
            </linearGradient>
          </defs>
          <CartesianGrid vertical={false} strokeDasharray="2 4" />
          <XAxis
            dataKey="date"
            tickLine={false}
            axisLine={false}
            minTickGap={48}
            tickFormatter={(d) => formatDate(d)}
          />
          <YAxis
            tickLine={false}
            axisLine={false}
            width={64}
            domain={["auto", "auto"]}
            tickFormatter={(v: number) => money(v, baseCurrency, 0)}
          />
          <ChartTooltip
            content={
              <ChartTooltipContent
                labelFormatter={(l) => formatDate(String(l), true)}
              />
            }
          />
          <Area
            dataKey="value"
            type="monotone"
            stroke="var(--color-value)"
            strokeWidth={1.75}
            fill="url(#a-fill)"
            isAnimationActive={false}
          />
          <Line
            dataKey="netInvested"
            type="stepAfter"
            stroke="var(--color-netInvested)"
            strokeWidth={1.25}
            strokeDasharray="3 3"
            dot={false}
            isAnimationActive={false}
          />
        </AreaChart>
      </ChartContainer>
    </>
  )
}

function Facts({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div>
      <h2 className="mb-2 text-[14px] font-medium">{title}</h2>
      <dl className="text-[13px]">{children}</dl>
    </div>
  )
}

function Fact({
  label,
  value,
  toneOf,
  strong,
}: {
  label: string
  value: string
  toneOf?: string | number | null
  strong?: boolean
}) {
  return (
    <div
      className={cn(
        "flex h-8 items-center justify-between border-b border-dashed last:border-0",
        strong && "mt-1 border-t border-b-0 border-solid pt-1 font-medium"
      )}
    >
      <dt className={strong ? "" : "text-muted-foreground"}>{label}</dt>
      <dd className={tone(toneOf)}>{value}</dd>
    </div>
  )
}
