"use client";

import { Card, ToastProvider } from "@superhost/ui";

import { PREFERENCES_NOTE } from "../preferences";
import { pushCardVisible } from "../push";
import type { FeedPage, Preferences, PushPanel } from "../types";
import { BrowserPushCard } from "./browser-push-card";
import { FeedList } from "./feed-list";
import { PreferencesTable } from "./preferences-table";

/*
 * The three sections of `/account/notifications` (design-tokens.md §9.5): the list, the Browser
 * notifications card (only when the website has push for this guest) and "What we send you". The toast
 * provider is mounted here, since the website root does not mount one; the toasts only come from this page.
 */

export function NotificationsView({
  feed,
  preferences,
  push,
  localhost,
}: {
  feed: FeedPage;
  preferences: Preferences;
  push: PushPanel;
  localhost: boolean;
}) {
  const appId = push.status.appId;
  return (
    <ToastProvider>
      <div className="flex flex-col gap-4">
        <Card className="flex min-w-0 flex-col gap-5">
          <h2 className="m-0 font-sans text-subheading font-medium text-ink">Notifications</h2>
          <FeedList initial={feed} />
        </Card>

        {pushCardVisible(push.status) && appId !== null ? (
          <BrowserPushCard appId={appId} active={push.status.active} localhost={localhost} />
        ) : null}

        <Card className="flex min-w-0 flex-col gap-5">
          <h2 className="m-0 font-sans text-subheading font-medium text-ink">What we send you</h2>
          <p className="m-0 font-sans text-body-sm text-slate">{PREFERENCES_NOTE}</p>
          <PreferencesTable preferences={preferences} />
        </Card>
      </div>
    </ToastProvider>
  );
}
