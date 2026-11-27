import type { ComponentProps } from "react"
import { NavLink, useMatch } from "react-router"
import { ChartPieIcon } from "lucide-react"

import { href, type NavItem as NavEntry, type Registry } from "@/app/registry"
import {
  Sidebar,
  SidebarContent,
  SidebarFooter,
  SidebarGroup,
  SidebarGroupContent,
  SidebarHeader,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
} from "@/components/ui/sidebar"

export function AppSidebar({
  registry,
  ...props
}: { registry: Registry } & ComponentProps<typeof Sidebar>) {
  return (
    <Sidebar collapsible="offcanvas" {...props}>
      <SidebarHeader>
        <SidebarMenu>
          <SidebarMenuItem>
            <SidebarMenuButton
              className="data-[slot=sidebar-menu-button]:p-1.5!"
              render={<NavLink to="/" />}
            >
              <ChartPieIcon className="size-5!" />
              <span className="text-base font-semibold">Spectra</span>
            </SidebarMenuButton>
          </SidebarMenuItem>
        </SidebarMenu>
      </SidebarHeader>
      <SidebarContent>
        <NavGroup items={registry.navigation("main")} />
        <NavGroup items={registry.navigation("footer")} className="mt-auto" />
      </SidebarContent>
      <SidebarFooter />
    </Sidebar>
  )
}

function NavGroup({
  items,
  className,
}: {
  items: NavEntry[]
  className?: string
}) {
  return (
    <SidebarGroup className={className}>
      <SidebarGroupContent>
        <SidebarMenu>
          {items.map((item) => (
            <NavItem key={item.path} item={item} />
          ))}
        </SidebarMenu>
      </SidebarGroupContent>
    </SidebarGroup>
  )
}

function NavItem({ item }: { item: NavEntry }) {
  const to = href(item.path)
  const isActive = useMatch({ path: to, end: item.path === "" }) !== null

  return (
    <SidebarMenuItem>
      <SidebarMenuButton
        isActive={isActive}
        tooltip={item.title}
        render={<NavLink to={to} end />}
      >
        <item.icon />
        <span>{item.title}</span>
      </SidebarMenuButton>
    </SidebarMenuItem>
  )
}
