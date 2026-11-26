import type { ComponentProps } from "react"
import { NavLink, useMatch } from "react-router"
import { ChartPieIcon } from "lucide-react"

import { screenHref, type Registry, type Screen } from "@/app/registry"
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
        <NavGroup screens={registry.navigation("main")} />
        <NavGroup screens={registry.navigation("footer")} className="mt-auto" />
      </SidebarContent>
      <SidebarFooter />
    </Sidebar>
  )
}

function NavGroup({
  screens,
  className,
}: {
  screens: Screen[]
  className?: string
}) {
  return (
    <SidebarGroup className={className}>
      <SidebarGroupContent>
        <SidebarMenu>
          {screens.map((screen) => (
            <NavItem key={screen.path} screen={screen} />
          ))}
        </SidebarMenu>
      </SidebarGroupContent>
    </SidebarGroup>
  )
}

function NavItem({ screen }: { screen: Screen }) {
  const href = screenHref(screen)
  const isActive = useMatch({ path: href, end: screen.path === "" }) !== null

  return (
    <SidebarMenuItem>
      <SidebarMenuButton
        isActive={isActive}
        tooltip={screen.title}
        render={<NavLink to={href} end />}
      >
        <screen.icon />
        <span>{screen.title}</span>
      </SidebarMenuButton>
    </SidebarMenuItem>
  )
}
