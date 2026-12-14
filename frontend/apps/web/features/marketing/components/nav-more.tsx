"use client";

import { ChevronDown } from "lucide-react";
import Link from "next/link";
import { usePathname } from "next/navigation";

import { cn, Menu, MenuContent, MenuItem, MenuTrigger } from "@superhost/ui";

import { nav } from "../content";
import { homeAnchorClick, isCurrentPath, NAV_LINK_CLASS } from "./nav-helpers";

/*
 * One constant element per item, built once at module scope: Base UI clones it for the `render`
 * prop, so the items are not rebuilt on every render (the same pattern as account-menu.tsx).
 */
const MORE_ITEMS = nav.more.links.map((link) => ({
  href: link.href,
  label: link.label,
  element: <Link prefetch={false} href={link.href} />,
}));

export function NavMore() {
  const pathname = usePathname();
  const current = MORE_ITEMS.some((item) => isCurrentPath(pathname, item.href));

  return (
    <Menu>
      <MenuTrigger
        aria-current={current ? "page" : undefined}
        className={cn(
          NAV_LINK_CLASS,
          "cursor-pointer gap-1 rounded-btn-sm bg-transparent p-0",
          current && "text-ink",
        )}
      >
        {nav.more.label}
        <ChevronDown aria-hidden="true" size={16} strokeWidth={1.5} />
      </MenuTrigger>
      <MenuContent align="center">
        {MORE_ITEMS.map((item) => (
          <MenuItem
            key={item.href}
            render={item.element}
            aria-current={isCurrentPath(pathname, item.href) ? "page" : undefined}
            onClick={homeAnchorClick}
          >
            {item.label}
          </MenuItem>
        ))}
      </MenuContent>
    </Menu>
  );
}
