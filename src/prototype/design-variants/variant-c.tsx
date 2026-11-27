/**
 * PROTOTYPE (throwaway) · Variant C "Statement".
 *
 * No sidebar: navigation is a row of pill tabs in a top bar, content is one
 * centred column. The value chart is the hero, full width, with the
 * Portfolio value set into it. Below, everything reads as grouped tables
 * with section headings, like a printed account statement.
 */
import { useMemo, useState, type ReactNode } from "react"
import { NavLink, useMatch } from "react-router"
import { Area, AreaChart, Line, ReferenceDot, XAxis, YAxis } from "recharts"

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

export function ShellC({
  registry,
  children,
}: {
  registry: Registry
  children: ReactNode
}) {
  const footer = registry.navigation("footer")
  return (
    <div className="flex h-svh flex-col bg-background text-foreground">
      <header className="flex h-14 shrink-0 items-center gap-6 border-b px-6">
        <span className="text-[17px] font-semibold tracking-[-0.02em]">
          Spectra
        </span>
        <nav className="flex gap-1">
          {registry.navigation("main").map((item) => (
            <Tab key={item.path} item={item} />
          ))}
        </nav>
        <div className="ml-auto flex gap-1">
          {footer.map((item) => (
            <Tab key={item.path} item={item} iconOnly />
          ))}
        </div>
      </header>
      <main className="min-h-0 flex-1 overflow-auto">{children}</main>
    </div>
  )
}

function Tab({ item, iconOnly }: { item: NavItem; iconOnly?: boolean }) {
  const to = href(item.path)
  const active = useMatch({ path: to, end: item.path === "" }) !== null
  return (
    <NavLink
      to={to}
      end
      title={item.title}
      className={cn(
        "flex h-8 items-center gap-2 rounded-full px-3.5 text-[14px] text-muted-foreground transition-colors hover:text-foreground",
        iconOnly && "w-8 justify-center px-0",
        active && "bg-secondary font-medium text-foreground"
      )}
    >
      {iconOnly ? <item.icon className="size-4" /> : item.title}
    </NavLink>
  )
}

/** The top bar already says where you are; only non-Dashboard screens get a title. */
export function HeaderC({ title }: { title: string }) {
  return (
    <div className="mx-auto w-full max-w-[1120px] px-6 pt-8 pb-2">
      <h1 className="text-[26px] font-semibold tracking-[-0.02em]">{title}</h1>
    </div>
  )
}

export function DashboardC() {
  const { data: summary } = useSummary()
  if (!summary) return null
  const r = summary.totalReturn
  const parts = [
    { label: "Unrealized P/L", m: r.unrealizedPl?.amount },
    { label: "Realized P/L", m: r.realizedPl?.amount },
    { label: "Net Dividends", m: r.netDividends?.amount },
    { label: "Interest", m: r.interest?.amount },
    { label: "Fees", m: r.fees ? String(-Number(r.fees.amount)) : undefined },
  ]
  const total = Number(r.total?.amount ?? 0)
  return (
    <div className="mx-auto w-full max-w-[1120px] px-6 pb-24">
      <Hero
        value={money(summary.value?.amount, summary.baseCurrency)}
        change={`${signedMoney(r.total?.amount)} (${pct(r.totalPct, true)})`}
        changeTone={tone(r.total?.amount)}
      />

      <Section title="Return" note="All time, in the Base Currency">
        <Table head={["Source", "Amount", "Share of return"]}>
          {parts.map((p) => (
            <Row key={p.label}>
              <td>{p.label}</td>
              <td className={cn("text-right", tone(p.m))}>
                {signedMoney(p.m)}
              </td>
              <td className="text-right text-muted-foreground">
                {total && p.m ? pct((Number(p.m) / total) * 100) : "–"}
              </td>
            </Row>
          ))}
          <Row strong>
            <td>Total return</td>
            <td className={cn("text-right", tone(r.total?.amount))}>
              {signedMoney(r.total?.amount)}
            </td>
            <td className="text-right">
              {pct(r.totalPct, true)} of net invested
            </td>
          </Row>
        </Table>
      </Section>

      <AllocationTable />

      <Section
        title="Cash"
        note={`${money(summary.cashValue?.amount)} across ${summary.cash.length} currencies`}
      >
        <Table head={["Currency", "Balance", `In ${summary.baseCurrency}`]}>
          {summary.cash.map((c) => (
            <Row key={c.balance.currency}>
              <td>{c.balance.currency}</td>
              <td className="text-right">
                {money(c.balance.amount, c.balance.currency)}
              </td>
              <td className="text-right text-muted-foreground">
                {money(c.base?.amount)}
              </td>
            </Row>
          ))}
        </Table>
      </Section>
    </div>
  )
}

function Hero({
  value,
  change,
  changeTone,
}: {
  value: string
  change: string
  changeTone: string
}) {
  const [range, setRange] = useState<Range>("1Y")
  const { rows, baseCurrency } = useHistory(range)
  const last = rows?.at(-1)
  const domain = useMemo(() => {
    const values = (rows ?? []).flatMap((r) => [
      r.value ?? 0,
      r.netInvested ?? 0,
    ])
    const min = Math.min(...values)
    const max = Math.max(...values)
    return [min - (max - min) * 0.05, max + (max - min) * 0.35]
  }, [rows])
  return (
    <section className="relative mt-8 overflow-hidden rounded-(--radius) border">
      <div className="absolute inset-x-0 top-0 z-10 flex items-start justify-between p-7">
        <div>
          <p className="text-[14px] text-muted-foreground">Portfolio value</p>
          <p className="mt-1 text-[52px] leading-none font-semibold tracking-[-0.035em]">
            {value}
          </p>
          <p className={cn("mt-2 text-[15px] font-medium", changeTone)}>
            {change}
          </p>
        </div>
        <div className="flex rounded-full border bg-background p-0.5 text-[13px]">
          {RANGES.map((r) => (
            <button
              key={r}
              onClick={() => setRange(r)}
              className={cn(
                "h-7 rounded-full px-3 text-muted-foreground",
                r === range && "bg-primary font-medium text-primary-foreground"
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
        className="aspect-auto h-[380px] w-full pt-16"
      >
        <AreaChart
          data={rows}
          margin={{ left: 0, right: 10, top: 0, bottom: 0 }}
        >
          <defs>
            <linearGradient id="c-fill" x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stopColor="var(--chart-1)" stopOpacity={0.14} />
              <stop offset="100%" stopColor="var(--chart-1)" stopOpacity={0} />
            </linearGradient>
          </defs>
          <XAxis dataKey="date" hide />
          <YAxis hide domain={domain} />
          <ChartTooltip
            content={
              <ChartTooltipContent
                labelFormatter={(l) => formatDate(String(l), true)}
                formatter={(v, name) => (
                  <span className="flex w-full justify-between gap-4">
                    <span className="text-muted-foreground">
                      {name === "value" ? "Value" : "Net invested"}
                    </span>
                    <span>{money(Number(v), baseCurrency)}</span>
                  </span>
                )}
              />
            }
          />
          <Line
            dataKey="netInvested"
            type="stepAfter"
            stroke="var(--color-netInvested)"
            strokeWidth={1.25}
            strokeDasharray="4 4"
            dot={false}
            isAnimationActive={false}
          />
          <Area
            dataKey="value"
            type="monotone"
            stroke="var(--color-value)"
            strokeWidth={2}
            fill="url(#c-fill)"
            isAnimationActive={false}
          />
          {last?.value != null && (
            <ReferenceDot
              x={last.date}
              y={last.value}
              r={4.5}
              fill="var(--marker)"
              stroke="var(--background)"
              strokeWidth={2}
            />
          )}
        </AreaChart>
      </ChartContainer>
      <div className="flex justify-between border-t px-7 py-2.5 text-[12.5px] text-muted-foreground">
        <span>{rows?.[0] ? formatDate(rows[0].date, true) : ""}</span>
        <span className="flex items-center gap-4">
          <span className="flex items-center gap-1.5">
            <span className="h-0.5 w-3 bg-(--chart-1)" />
            Value
          </span>
          <span className="flex items-center gap-1.5">
            <span className="w-3 border-t border-dashed border-(--chart-2)" />
            Net invested
          </span>
        </span>
        <span>{last ? formatDate(last.date, true) : ""}</span>
      </div>
    </section>
  )
}

function AllocationTable() {
  const [dimension, setDimension] = useState<AllocationDimension>("holding")
  const data = useAllocation(dimension)
  const max = Math.max(...(data?.slices.map((s) => Number(s.percent)) ?? [1]))
  return (
    <Section
      title="Allocation"
      action={
        <div className="flex gap-1 text-[13px]">
          {DIMENSIONS.map((d) => (
            <button
              key={d.value}
              onClick={() => setDimension(d.value)}
              className={cn(
                "h-7 rounded-full px-3 text-muted-foreground hover:text-foreground",
                d.value === dimension &&
                  "bg-secondary font-medium text-foreground"
              )}
            >
              {d.label}
            </button>
          ))}
        </div>
      }
    >
      <Table
        head={[
          DIMENSIONS.find((d) => d.value === dimension)!.label,
          "Market value",
          "Weight",
        ]}
      >
        {data?.slices.map((s) => (
          <Row key={s.key ?? "unknown"}>
            <td className="max-w-0 truncate">
              {sliceLabel(dimension, s.key, s.label)}
            </td>
            <td className="text-right">
              {money(s.value.amount, s.value.currency)}
            </td>
            <td>
              <div className="flex items-center justify-end gap-3">
                <span className="w-12 text-right">{pct(s.percent)}</span>
                <span className="h-2 w-32 overflow-hidden rounded-full bg-secondary">
                  <span
                    className="block h-full rounded-full bg-primary"
                    style={{ width: `${(Number(s.percent) / max) * 100}%` }}
                  />
                </span>
              </div>
            </td>
          </Row>
        ))}
      </Table>
    </Section>
  )
}

function Section({
  title,
  note,
  action,
  children,
}: {
  title: string
  note?: string
  action?: ReactNode
  children: ReactNode
}) {
  return (
    <section className="mt-14">
      <div className="mb-2 flex items-end justify-between gap-4">
        <div className="flex items-baseline gap-3">
          <h2 className="text-[22px] font-semibold tracking-[-0.02em]">
            {title}
          </h2>
          {note && (
            <span className="text-[14px] text-muted-foreground">{note}</span>
          )}
        </div>
        {action}
      </div>
      {children}
    </section>
  )
}

function Table({ head, children }: { head: string[]; children: ReactNode }) {
  return (
    <table className="w-full table-fixed text-[14.5px]">
      <thead>
        <tr className="h-10 border-b text-[13.5px] text-muted-foreground [&>th]:font-normal">
          {head.map((h, i) => (
            <th key={h} className={i === 0 ? "w-1/2 text-left" : "text-right"}>
              {h}
            </th>
          ))}
        </tr>
      </thead>
      <tbody>{children}</tbody>
    </table>
  )
}

function Row({ children, strong }: { children: ReactNode; strong?: boolean }) {
  return (
    <tr className={cn("h-14 border-b", strong && "border-b-0 font-semibold")}>
      {children}
    </tr>
  )
}
