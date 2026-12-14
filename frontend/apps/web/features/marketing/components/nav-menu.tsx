"use client";

import { Menu as MenuIcon } from "lucide-react";
import Link from "next/link";
import { usePathname } from "next/navigation";
import { type MouseEvent, type ReactNode, useCallback, useId, useState } from "react";

import { Popover, PopoverContent, PopoverTrigger } from "@superhost/ui";

import { authClient } from "../../../lib/auth-client";
import { endChatSession } from "../../chat";
import { releaseBrowserPushForSignOut } from "../../notifications";
import { homeAnchorClick, isCurrentPath } from "./nav-helpers";

const ITEM =
  "flex min-h-11 items-center rounded-btn-sm px-3 font-sans text-body font-medium text-ink hover:bg-mist";

interface NavLink {
  href: string;
  label: string;
}

interface NavGroup {
  label: string;
  links: readonly NavLink[];
}

export function NavMenu({ groups, signedIn }: { groups: readonly NavGroup[]; signedIn: boolean }) {
  const pathname = usePathname();
  // A new key remounts the popover closed on every route change (including the back button), so no
  // effect has to write state. In-page anchors close on their own click.
  return <NavMenuPopover key={pathname} groups={groups} signedIn={signedIn} />;
}

function NavMenuPopover({ groups, signedIn }: { groups: readonly NavGroup[]; signedIn: boolean }) {
  const pathname = usePathname();
  const [open, setOpen] = useState(false);
  const close = useCallback(() => setOpen(false), []);

  // One stable handler for every group link: an in-page anchor scrolls, then the popover closes.
  const onNavClick = useCallback(
    (event: MouseEvent<HTMLElement>) => {
      homeAnchorClick(event);
      close();
    },
    [close],
  );

  const signOut = useCallback(async () => {
    await releaseBrowserPushForSignOut();
    const { error } = await authClient.signOut();
    if (error) return;
    await endChatSession().catch(() => undefined);
    close();
    window.location.assign("/");
  }, [close]);

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger className="inline-flex size-11 cursor-pointer items-center justify-center rounded-btn-sm border-[1.5px] border-ink bg-transparent text-ink hover:bg-mist motion-reduce:transition-none">
        <MenuIcon aria-hidden="true" size={20} strokeWidth={1.5} />
        <span className="sr-only">Menu</span>
      </PopoverTrigger>
      <PopoverContent
        align="end"
        collisionPadding={12}
        className="min-w-64 overflow-y-auto p-2 max-h-(--available-height)"
      >
        <nav aria-label="Site">
          {groups.map((group) => (
            <NavMenuGroup key={group.label} label={group.label}>
              {group.links.map((link) => {
                const active = isCurrentPath(pathname, link.href);
                return (
                  <li key={link.href}>
                    <Link
                      prefetch={false}
                      href={link.href}
                      aria-current={active ? "page" : undefined}
                      className={ITEM}
                      onClick={onNavClick}
                    >
                      {link.label}
                    </Link>
                  </li>
                );
              })}
            </NavMenuGroup>
          ))}
        </nav>
        <div className="mt-2 flex flex-col gap-2 border-t border-mortar px-1 pt-3">
          {signedIn ? (
            <>
              <Link prefetch={false} href="/bookings" className={ITEM} onClick={close}>
                My bookings
              </Link>
              <Link prefetch={false} href="/account/notifications" className={ITEM} onClick={close}>
                Notifications
              </Link>
              <Link prefetch={false} href="/account" className={ITEM} onClick={close}>
                Account
              </Link>
              <button
                type="button"
                onClick={signOut}
                className={`${ITEM} cursor-pointer text-left`}
              >
                Sign out
              </button>
            </>
          ) : (
            <Link
              href="/sign-in"
              className="inline-flex min-h-11 items-center justify-center rounded-btn-sm border-[1.5px] border-slate px-4 font-sans text-body font-medium text-slate hover:border-ink hover:text-ink"
              onClick={close}
            >
              Sign in
            </Link>
          )}
        </div>
      </PopoverContent>
    </Popover>
  );
}

function NavMenuGroup({ label, children }: { label: string; children: ReactNode }) {
  const labelId = useId();
  return (
    <section aria-labelledby={labelId} className="flex flex-col">
      <p
        id={labelId}
        className="m-0 px-3 pt-3 pb-1 font-mono text-caption uppercase tracking-[0.08em] text-slate"
      >
        {label}
      </p>
      <ul className="m-0 flex list-none flex-col p-0">{children}</ul>
    </section>
  );
}
