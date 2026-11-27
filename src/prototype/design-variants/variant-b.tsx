/**
 * PROTOTYPE (throwaway) · Variant B "Inspector".
 *
 * Slate rail as the only dark surface; white workspace. The Dashboard leads
 * with the Holdings themselves (a dense list with weight bars), and the
 * Portfolio's numbers live in a grey inspector pane on the right: three big
 * figures, the value chart, then allocation rows with progress rings.
 */
import { useState, type ReactNode } from "react"
import { NavLink, useMatch } from "react-router"
import { Area, AreaChart, XAxis, YAxis } from "recharts"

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
  useHoldings,
  useSummary,
  type Range,
} from "./data"

export function ShellB({
  registry,
  children,
}: {
  registry: Registry
  children: ReactNode
}) {
  return (
    <div className="flex h-svh bg-background text-foreground">
      <aside className="flex w-56 shrink-0 flex-col bg-sidebar px-3 py-4 text-sidebar-foreground">
        <div className="mb-5 flex items-center gap-2 px-2">
          <span className="grid size-6 place-items-center rounded-[5px] bg-sidebar-primary text-[12px] font-semibold text-sidebar-primary-foreground">
            S
          </span>
          <span className="text-[14px] font-semibold text-white">Spectra</span>
        </div>
        <p className="mb-1 px-2 text-[12px] text-sidebar-foreground/60">
          Portfolio
        </p>
        <Nav items={registry.navigation("main")} />
        <div className="mt-auto">
          <Nav items={registry.navigation("footer")} />
        </div>
      </aside>
      <main className="flex min-w-0 flex-1 flex-col overflow-hidden">
        {children}
      </main>
    </div>
  )
}

function Nav({ items }: { items: NavItem[] }) {
  return (
    <nav className="flex flex-col">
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
        "flex h-8 items-center gap-2.5 rounded-[5px] px-2 text-[13.5px] hover:bg-sidebar-accent hover:text-white",
        active && "bg-sidebar-accent text-white"
      )}
    >
      <item.icon className={cn("size-4", active && "text-sidebar-primary")} />
      {item.title}
    </NavLink>
  )
}

export function HeaderB({ title }: { title: string }) {
  return (
    <header className="flex h-12 shrink-0 items-center gap-2 border-b px-5 text-[13.5px]">
      <span className="text-muted-foreground">Spectra</span>
      <span className="text-muted-foreground/60">/</span>
      <h1 className="font-medium">{title}</h1>
    </header>
  )
}

export function DashboardB() {
  return (
    <div className="flex min-h-0 flex-1">
      <HoldingsList />
      <Inspector />
    </div>
  )
}

function initials(name: string) {
  return name
    .split(/\s+/)
    .slice(0, 2)
    .map((w) => w[0])
    .join("")
    .toUpperCase()
}

function HoldingsList() {
  const { data } = useHoldings()
  const open = (data ?? []).filter((h) => !h.closed)
  const sorted = [...open].sort(
    (a, b) =>
      Number(b.valuation?.weight ?? 0) - Number(a.valuation?.weight ?? 0)
  )
  const max = Math.max(
    ...sorted.map((h) => Number(h.valuation?.weight ?? 0)),
    1
  )
  return (
    <section className="min-w-0 flex-1 overflow-auto">
      <div className="flex items-baseline gap-2 px-6 pt-6 pb-3">
        <h2 className="text-[18px] font-semibold">Holdings</h2>
        <span className="text-[13px] text-muted-foreground">
          {sorted.length} open
        </span>
      </div>
      <table className="w-full text-[13.5px]">
        <thead>
          <tr className="h-9 border-b text-left text-[12.5px] text-muted-foreground [&>th]:font-normal">
            <th className="pl-6">Holding</th>
            <th className="w-[200px]">Weight</th>
            <th className="w-[140px] pr-6 text-right">Value</th>
            <th className="w-[190px] pr-6 text-right">Unrealized P/L</th>
          </tr>
        </thead>
        <tbody>
          {sorted.map((h) => {
            const v = h.valuation
            const weight = Number(v?.weight ?? 0)
            return (
              <tr
                key={h.instrument.isin}
                className="h-[52px] border-b hover:bg-muted/60"
              >
                <td className="pr-6 pl-6">
                  <NavLink
                    to={`/holdings/${h.instrument.isin}`}
                    className="flex items-center gap-3"
                  >
                    <span className="grid size-7 shrink-0 place-items-center rounded-[5px] bg-secondary text-[11px] font-semibold text-muted-foreground">
                      {initials(h.instrument.name)}
                    </span>
                    <span className="min-w-0">
                      <span className="block truncate font-medium">
                        {h.instrument.name}
                      </span>
                      <span className="block text-[12px] text-muted-foreground">
                        {v?.ticker ?? h.instrument.isin}
                      </span>
                    </span>
                  </NavLink>
                </td>
                <td>
                  <div className="flex items-center gap-3">
                    <span className="h-1.5 w-28 overflow-hidden rounded-full bg-secondary">
                      <span
                        className="block h-full rounded-full bg-primary"
                        style={{ width: `${(weight / max) * 100}%` }}
                      />
                    </span>
                    <span className="text-muted-foreground">{pct(weight)}</span>
                  </div>
                </td>
                <td className="text-right">
                  {money(v?.base?.marketValue.amount)}
                </td>
                <td className="pr-6 text-right whitespace-nowrap">
                  <span className={tone(v?.base?.unrealizedPl?.amount)}>
                    {signedMoney(v?.base?.unrealizedPl?.amount)}
                  </span>
                  <span className="ml-2 inline-block w-14 text-[12px] text-muted-foreground">
                    {pct(v?.base?.unrealizedPlPct, true)}
                  </span>
                </td>
              </tr>
            )
          })}
        </tbody>
      </table>
    </section>
  )
}

function Inspector() {
  const { data: summary } = useSummary()
  const [range, setRange] = useState<Range>("1Y")
  const { rows, baseCurrency } = useHistory(range)
  if (!summary) return null
  const r = summary.totalReturn
  return (
    <aside className="w-[400px] shrink-0 overflow-auto border-l bg-muted">
      <div className="px-6 pt-6">
        <p className="text-[13px] text-muted-foreground">Portfolio</p>
        <div className="mt-4 grid grid-cols-3 gap-4">
          <Stat
            value={money(summary.value?.amount, baseCurrency, 0)}
            label="value"
          />
          <Stat
            value={pct(r.totalPct, true)}
            label="total return"
            className={tone(r.totalPct)}
          />
          <Stat
            value={money(summary.netDividendsThisYear?.amount, baseCurrency, 0)}
            label={`dividends ${new Date().getFullYear()}`}
          />
        </div>
      </div>

      <div className="mt-6 border-t px-6 pt-5">
        <div className="mb-3 flex items-center justify-between text-[12.5px]">
          <div className="flex items-center gap-4 text-muted-foreground">
            <span className="flex items-center gap-1.5">
              <span className="h-0.5 w-3 bg-primary" />
              Value
            </span>
            <span className="flex items-center gap-1.5">
              <span className="h-0.5 w-3 bg-(--chart-2)" />
              Net invested
            </span>
          </div>
          <div className="flex gap-0.5">
            {RANGES.map((x) => (
              <button
                key={x}
                onClick={() => setRange(x)}
                className={cn(
                  "h-6 rounded px-1.5 text-muted-foreground",
                  x === range && "bg-background font-medium text-foreground"
                )}
              >
                {x}
              </button>
            ))}
          </div>
        </div>
        <ChartContainer
          config={{
            value: { label: "Value", color: "var(--chart-1)" },
            netInvested: { label: "Net invested", color: "var(--chart-2)" },
          }}
          className="aspect-auto h-48 w-full"
        >
          <AreaChart data={rows} margin={{ left: 0, right: 0, top: 4 }}>
            <defs>
              <linearGradient id="b-fill" x1="0" y1="0" x2="0" y2="1">
                <stop
                  offset="0%"
                  stopColor="var(--chart-1)"
                  stopOpacity={0.28}
                />
                <stop
                  offset="100%"
                  stopColor="var(--chart-1)"
                  stopOpacity={0}
                />
              </linearGradient>
            </defs>
            <XAxis
              dataKey="date"
              tickLine={false}
              axisLine={false}
              minTickGap={60}
              tickFormatter={(d) => formatDate(d)}
            />
            <YAxis hide domain={["auto", "auto"]} />
            <ChartTooltip
              content={
                <ChartTooltipContent
                  labelFormatter={(l) => formatDate(String(l), true)}
                />
              }
            />
            <Area
              dataKey="netInvested"
              type="stepAfter"
              stroke="var(--color-netInvested)"
              strokeWidth={1.25}
              fill="none"
              isAnimationActive={false}
            />
            <Area
              dataKey="value"
              type="monotone"
              stroke="var(--color-value)"
              strokeWidth={1.75}
              fill="url(#b-fill)"
              isAnimationActive={false}
            />
          </AreaChart>
        </ChartContainer>
      </div>

      <div className="mt-5 border-t px-6 py-5">
        <dl className="grid grid-cols-2 gap-x-6 gap-y-2 text-[13px]">
          <Pair
            label="Unrealized P/L"
            value={signedMoney(r.unrealizedPl?.amount)}
            toneOf={r.unrealizedPl?.amount}
          />
          <Pair
            label="Realized P/L"
            value={signedMoney(r.realizedPl?.amount)}
            toneOf={r.realizedPl?.amount}
          />
          <Pair
            label="Net Dividends"
            value={signedMoney(r.netDividends?.amount)}
            toneOf={r.netDividends?.amount}
          />
          <Pair
            label="Fees"
            value={signedMoney(r.fees ? -Number(r.fees.amount) : null)}
          />
          <Pair
            label="Net invested"
            value={money(summary.netInvested?.amount)}
          />
          <Pair label="Cash" value={money(summary.cashValue?.amount)} />
        </dl>
      </div>

      <AllocationRings />
    </aside>
  )
}

function Stat({
  value,
  label,
  className,
}: {
  value: string
  label: string
  className?: string
}) {
  return (
    <div>
      <div
        className={cn(
          "text-[22px] leading-tight font-medium tracking-tight",
          className
        )}
      >
        {value}
      </div>
      <div className="text-[13px] text-muted-foreground">{label}</div>
    </div>
  )
}

function Pair({
  label,
  value,
  toneOf,
}: {
  label: string
  value: string
  toneOf?: string | null
}) {
  return (
    <div>
      <dt className="text-[12px] text-muted-foreground">{label}</dt>
      <dd className={tone(toneOf)}>{value}</dd>
    </div>
  )
}

function Ring({ percent }: { percent: number }) {
  const c = 2 * Math.PI * 6
  return (
    <svg viewBox="0 0 16 16" className="size-4 -rotate-90" aria-hidden>
      <circle
        cx="8"
        cy="8"
        r="6"
        fill="none"
        stroke="var(--border)"
        strokeWidth="2.25"
      />
      <circle
        cx="8"
        cy="8"
        r="6"
        fill="none"
        stroke="var(--primary)"
        strokeWidth="2.25"
        strokeDasharray={`${(percent / 100) * c} ${c}`}
      />
    </svg>
  )
}

function AllocationRings() {
  const [dimension, setDimension] = useState<AllocationDimension>("currency")
  const data = useAllocation(dimension)
  return (
    <div className="border-t px-6 py-5">
      <div className="mb-3 grid grid-cols-4 gap-1 text-[12.5px]">
        {DIMENSIONS.filter((d) => d.value !== "holding").map((d) => (
          <button
            key={d.value}
            onClick={() => setDimension(d.value)}
            className={cn(
              "h-7 rounded-full border bg-background text-muted-foreground",
              d.value === dimension &&
                "border-transparent bg-foreground text-background"
            )}
          >
            {d.label}
          </button>
        ))}
      </div>
      <ul className="text-[13.5px]">
        {data?.slices.map((s) => (
          <li key={s.key ?? "unknown"} className="flex h-10 items-center gap-3">
            <span className="min-w-0 flex-1 truncate">
              {sliceLabel(dimension, s.key, s.label)}
            </span>
            <Ring percent={Number(s.percent)} />
            <span className="w-12 font-medium">{pct(s.percent)}</span>
            <span className="w-20 text-right text-muted-foreground">
              {money(s.value.amount, s.value.currency, 0)}
            </span>
          </li>
        ))}
      </ul>
    </div>
  )
}
