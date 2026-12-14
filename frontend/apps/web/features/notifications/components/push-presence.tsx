"use client";

import { useEffect } from "react";

import { pushStatusAction } from "../actions.ts";
import { ensureOneSignal, requestSdk } from "../onesignal-browser.ts";
import { pushCardVisible, shouldLoadSdk } from "../push.ts";
import { OneSignalLoader } from "./onesignal-loader";

/*
 * Keeps the SDK for a guest who already has a subscription on this account, on every page of the
 * website, so a sign-out from any page can revoke this browser's subscription (providers.md §11.5).
 * A guest with no subscription never triggers a request here: this component only reads the status,
 * and the SDK loads when the guest presses the switch on the notifications page.
 */
export function PushPresence({ localhost }: { localhost: boolean }) {
  useEffect(() => {
    let cancelled = false;
    void (async () => {
      const result = await pushStatusAction().catch(() => null);
      if (cancelled || !result?.ok) return;
      const status = result.data;
      const appId = status.appId;
      if (!pushCardVisible(status) || appId === null) return;
      if (!shouldLoadSdk(status.active, false)) return;
      requestSdk();
      await ensureOneSignal(appId, localhost).catch(() => undefined);
    })();
    return () => {
      cancelled = true;
    };
  }, [localhost]);

  return <OneSignalLoader />;
}
