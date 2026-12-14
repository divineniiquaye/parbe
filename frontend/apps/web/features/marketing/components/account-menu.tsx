"use client";

import { LogOut } from "lucide-react";
import Link from "next/link";
import { useCallback } from "react";

import { Menu, MenuContent, MenuItem, MenuSeparator, MenuTrigger } from "@superhost/ui";

import { authClient } from "../../../lib/auth-client";
import { endChatSession } from "../../chat";
import { releaseBrowserPushForSignOut } from "../../notifications";

// Constant elements at module scope: react-perf (jsx-no-jsx-as-prop) flags fresh JSX per render.
const BOOKINGS_LINK = <Link href="/bookings" />;
const NOTIFICATIONS_LINK = <Link href="/account/notifications" />;
const ACCOUNT_LINK = <Link href="/account" />;

/*
 * The signed-in guest's menu (design-tokens.md §6): a name-initial chip opening My bookings,
 * Account and Sign out. Signing out ends the session domain-wide and clears the chat browser
 * identity, so the page reloads at the homepage rather than trusting cached signed-in content.
 */
export function AccountMenu({ name, email }: { name: string; email: string }) {
  const signOut = useCallback(async () => {
    await releaseBrowserPushForSignOut();
    const { error } = await authClient.signOut();
    if (error) return;
    await endChatSession().catch(() => undefined);
    window.location.assign("/");
  }, []);

  const initial = (name.trim() || email.trim()).charAt(0).toUpperCase() || "?";

  return (
    <Menu>
      <MenuTrigger
        aria-label={`Account menu: ${name.trim() || email}`}
        className="flex size-11 cursor-pointer items-center justify-center rounded-full border-[1.5px] border-ink bg-paper font-mono text-caption uppercase text-ink hover:bg-mist"
      >
        {initial}
      </MenuTrigger>
      <MenuContent align="end">
        <p className="m-0 truncate px-3 py-2 font-mono text-caption text-slate">
          {email || "Signed in"}
        </p>
        <MenuSeparator />
        <MenuItem render={BOOKINGS_LINK}>My bookings</MenuItem>
        <MenuItem render={NOTIFICATIONS_LINK}>Notifications</MenuItem>
        <MenuItem render={ACCOUNT_LINK}>Account</MenuItem>
        <MenuSeparator />
        <MenuItem onClick={signOut}>
          <LogOut aria-hidden="true" size={16} strokeWidth={1.5} className="mr-3" />
          Sign out
        </MenuItem>
      </MenuContent>
    </Menu>
  );
}
