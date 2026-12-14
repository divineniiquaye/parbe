"use client";

import {
  Building2,
  CalendarDays,
  CalendarRange,
  ChartNoAxesColumn,
  ChevronLeft,
  ChevronRight,
  Compass,
  History,
  Inbox,
  LayoutDashboard,
  Link2,
  Menu as MenuIcon,
  Plug,
  Settings,
  Sparkles,
  Star,
  UserRound,
  Users,
  Wrench,
} from "lucide-react";
import Link from "next/link";
import { usePathname } from "next/navigation";
import { type ReactNode, useCallback, useState } from "react";

import { ChatWaitingBadge } from "@/features/chat";
import { NotificationBell, useIsWide } from "@/features/notifications";
import { Logo } from "@superhost/brand";
import {
  Button,
  Card,
  cn,
  MonoLabel,
  type MonoLabelTone,
  Sheet,
  SheetContent,
  SheetTitle,
} from "@superhost/ui";

import { activeHref, type NavKey } from "../nav";
import { UserMenu } from "./user-menu";

const ICON: Record<NavKey, typeof LayoutDashboard> = {
  dashboard: LayoutDashboard,
  calendar: CalendarDays,
  reservations: CalendarRange,
  guests: UserRound,
  messages: Inbox,
  reviews: Star,
  cleaning: Sparkles,
  maintenance: Wrench,
  properties: Building2,
  listings: Link2,
  experiences: Compass,
  analytics: ChartNoAxesColumn,
  team: Users,
  audit: History,
  settings: Settings,
  integrations: Plug,
};

export interface AppShellProps {
  nav: { key: NavKey; label: string; href: string }[];
  orgName: string;
  user: { name: string; email: string; phone: string };
  children: ReactNode;
}

export function AppShell({ nav, orgName, user, children }: AppShellProps) {
  const pathname = usePathname();
  const wide = useIsWide();
  const [collapsed, setCollapsed] = useState(false);
  const [menuOpen, setMenuOpen] = useState(false);
  const toggleCollapsed = useCallback(() => setCollapsed((value) => !value), []);
  const openMenu = useCallback(() => setMenuOpen(true), []);
  const closeMenu = useCallback(() => setMenuOpen(false), []);

  return (
    <div className="min-h-dvh md:flex">
      <Card
        as="aside"
        tone="ink"
        size="sm"
        aria-label="Workspace"
        className={cn(
          "hidden md:sticky md:top-3 md:m-3 md:mr-0 md:flex md:h-[calc(100dvh-1.5rem)] md:shrink-0 md:flex-col md:gap-6 md:overflow-y-auto",
          collapsed ? "md:w-[72px] md:px-3" : "md:w-[248px]",
        )}
      >
        <div className="flex flex-col gap-3">
          <div
            className={cn(
              "flex items-center",
              collapsed ? "flex-col gap-3" : "justify-between gap-2",
            )}
          >
            <Logo
              variant={collapsed ? "mark" : "lockup"}
              tone="light"
              className="text-subheading-lg"
            />
            <button
              type="button"
              onClick={toggleCollapsed}
              aria-expanded={!collapsed}
              aria-label={collapsed ? "Expand sidebar" : "Collapse sidebar"}
              className="inline-flex size-11 shrink-0 cursor-pointer items-center justify-center rounded-btn-sm text-paper hover:bg-umber"
            >
              {collapsed ? (
                <ChevronRight aria-hidden="true" size={20} strokeWidth={1.5} />
              ) : (
                <ChevronLeft aria-hidden="true" size={20} strokeWidth={1.5} />
              )}
            </button>
          </div>
          {collapsed ? null : <OrgName name={orgName} tone="inverse" />}
        </div>

        <NavList nav={nav} pathname={pathname} collapsed={collapsed} tone="ink" />

        <div className={cn("mt-auto flex min-w-0 gap-2", collapsed ? "flex-col" : "items-center")}>
          {wide ? <NotificationBell variant="popover" surface="dark" /> : null}
          <div className={cn("min-w-0", collapsed ? "w-full" : "flex-1")}>
            <UserMenu
              name={user.name}
              email={user.email}
              phone={user.phone}
              collapsed={collapsed}
              tone="ink"
            />
          </div>
        </div>
      </Card>

      <div className="flex min-h-dvh min-w-0 flex-1 flex-col">
        <header className="sticky top-0 z-30 flex items-center justify-between gap-3 bg-canvas px-4 py-3 md:hidden">
          <Logo variant="lockup" tone="dark" className="text-subheading-lg" />
          <div className="flex items-center gap-1">
            {wide ? null : <NotificationBell variant="sheet" surface="light" />}
            <Button variant="ghost" size="sm" aria-expanded={menuOpen} onClick={openMenu}>
              <MenuIcon aria-hidden="true" size={18} strokeWidth={1.5} />
              Menu
            </Button>
          </div>
        </header>

        <Sheet open={menuOpen} onOpenChange={setMenuOpen}>
          <SheetContent side="right" className="flex flex-col gap-6 p-6 md:hidden">
            <SheetTitle className="m-0 font-mono text-caption font-normal uppercase text-slate">
              Navigation
            </SheetTitle>
            <OrgName name={orgName} tone="default" />
            <NavList
              nav={nav}
              pathname={pathname}
              collapsed={false}
              tone="paper"
              onNavigate={closeMenu}
            />
            <div className="mt-auto">
              <UserMenu
                name={user.name}
                email={user.email}
                phone={user.phone}
                collapsed={false}
                tone="paper"
                menuSide="top"
                onNavigate={closeMenu}
              />
            </div>
          </SheetContent>
        </Sheet>

        <main
          id="main"
          className="mx-auto w-full max-w-admin flex-1 px-4 py-6 md:px-6 xl:px-8 xl:py-8 min-[120rem]:px-10"
        >
          {children}
        </main>
      </div>
    </div>
  );
}

function OrgName({ name, tone }: { name: string; tone: MonoLabelTone }) {
  return (
    <MonoLabel tone={tone} title={name} className="block truncate px-1">
      {name}
    </MonoLabel>
  );
}

function NavList({
  nav,
  pathname,
  collapsed,
  tone,
  onNavigate,
}: {
  nav: AppShellProps["nav"];
  pathname: string;
  collapsed: boolean;
  tone: "ink" | "paper";
  onNavigate?: () => void;
}) {
  const onInk = tone === "ink";
  const current = activeHref(pathname, nav);
  return (
    <nav aria-label="Main" className="flex flex-col gap-1">
      {nav.map((item) => {
        const Icon = ICON[item.key];
        const active = item.href === current;
        return (
          <Link
            key={item.key}
            href={item.href}
            aria-current={active ? "page" : undefined}
            onClick={onNavigate}
            title={collapsed ? item.label : undefined}
            className={cn(
              "relative flex min-h-11 items-center gap-3 rounded-pill px-4 font-sans text-body-sm font-medium transition-colors duration-fast ease-out-quart motion-reduce:transition-none",
              collapsed && "justify-center px-0",
              onInk
                ? active
                  ? "bg-sandy text-ink"
                  : "text-mortar hover:bg-umber hover:text-paper"
                : active
                  ? "bg-ink text-paper"
                  : "text-slate hover:bg-mist hover:text-ink",
            )}
          >
            <Icon aria-hidden="true" size={18} strokeWidth={1.5} className="shrink-0" />
            <span className={collapsed ? "sr-only" : undefined}>{item.label}</span>
            {item.key === "messages" ? <ChatWaitingBadge collapsed={collapsed} /> : null}
          </Link>
        );
      })}
    </nav>
  );
}
