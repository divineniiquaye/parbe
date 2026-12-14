"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";

import { cn } from "@superhost/ui";

import { homeAnchorClick, isCurrentPath, NAV_LINK_CLASS } from "./nav-helpers";
import { NavMore } from "./nav-more";

interface NavLink {
  href: string;
  label: string;
}

export function NavLinks({ links }: { links: readonly NavLink[] }) {
  const pathname = usePathname();

  return (
    <ul className="m-0 flex h-14 list-none items-center gap-6 rounded-pill bg-paper px-6 p-0">
      {links.map((link) => {
        const active = isCurrentPath(pathname, link.href);
        return (
          <li key={link.href}>
            <Link
              prefetch={false}
              href={link.href}
              aria-current={active ? "page" : undefined}
              className={cn(NAV_LINK_CLASS, active && "text-ink")}
              onClick={homeAnchorClick}
            >
              {link.label}
            </Link>
          </li>
        );
      })}
      <li>
        <NavMore />
      </li>
    </ul>
  );
}
