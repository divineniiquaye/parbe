"use client";

import { LogOut, UserRound } from "lucide-react";
import { useRouter } from "next/navigation";
import { useCallback } from "react";

import { authClient } from "@/lib/auth-client";
import { Menu, MenuContent, MenuItem, MenuSeparator, MenuTrigger } from "@parbe/ui";

export function UserMenu({
  name,
  email,
  collapsed,
  tone,
  menuSide = "right",
  onNavigate,
}: {
  name: string;
  email: string;
  collapsed: boolean;
  tone: "ink" | "paper";
  menuSide?: "top" | "right";
  onNavigate?: () => void;
}) {
  const router = useRouter();
  const onInk = tone === "ink";

  const signOut = useCallback(async () => {
    await authClient.signOut();
    router.replace("/sign-in");
    router.refresh();
  }, [router]);

  const openDetails = useCallback(() => {
    onNavigate?.();
    router.push("/settings");
  }, [onNavigate, router]);

  return (
    <Menu>
      <MenuTrigger
        aria-label={`Account: ${name}`}
        className={
          onInk
            ? "flex min-h-11 w-full cursor-pointer items-center gap-3 rounded-btn-sm px-2 text-left text-paper hover:bg-umber"
            : "flex min-h-11 w-full cursor-pointer items-center gap-3 rounded-btn-sm border-[1.5px] border-taupe bg-paper px-3 text-left text-ink hover:border-ink"
        }
      >
        <span className="flex size-8 shrink-0 items-center justify-center rounded-full bg-paper font-mono text-caption text-ink uppercase">
          {name.charAt(0) || "?"}
        </span>
        <span className={collapsed ? "sr-only" : "min-w-0 flex-1"}>
          <span className="block truncate font-sans text-body-sm font-medium">{name}</span>
          <span className="block truncate font-mono text-caption opacity-70">{email}</span>
        </span>
      </MenuTrigger>
      <MenuContent side={menuSide} align="end" className="min-w-64">
        <p className="m-0 truncate px-3 py-2 font-mono text-caption text-slate">{email}</p>
        <MenuItem onClick={openDetails}>
          <UserRound aria-hidden="true" size={16} strokeWidth={1.5} className="mr-3" />
          Your account
        </MenuItem>
        <MenuSeparator />
        <MenuItem onClick={signOut}>
          <LogOut aria-hidden="true" size={16} strokeWidth={1.5} className="mr-3" />
          Sign out
        </MenuItem>
      </MenuContent>
    </Menu>
  );
}
