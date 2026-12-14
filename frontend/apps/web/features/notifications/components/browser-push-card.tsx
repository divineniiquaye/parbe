"use client";

import { useCallback, useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";

import { Card, Switch, toastManager } from "@superhost/ui";

import { subscribePushAction, unsubscribePushAction } from "../actions";
import {
  currentSubscriptionId,
  ensureOneSignal,
  getLoadedOneSignal,
  type OneSignalSdk,
  readBrowserFacts,
  requestSdk,
  waitForPushSubscriptionId,
} from "../onesignal-browser";
import {
  type BrowserFacts,
  browserState,
  initialChecked,
  pressDecision,
  shouldLoadSdk,
  switchState,
} from "../push";

/*
 * Browser notifications in this browser (design-tokens.md §9.5, providers.md §11.5). The SDK is
 * requested only for a guest with a subscription on this account or once the switch is pressed. Turning
 * on is always the guest's press: consent, permission, opt-in, then the subscription id goes to the API
 * through a server action. The switch shows on only after the API has saved it.
 */

const ENABLE_FAILED = "Browser notifications could not be turned on. Try again.";
const SDK_READY = "Tap again to allow browser notifications.";
const DISABLE_FAILED = "Could not turn off browser notifications. Try again.";
const BLOCKED =
  "Notifications are blocked for this site. Allow them in your browser settings, then try again.";
const IOS_NOT_INSTALLED =
  "On iPhone and iPad, add Ebaar Homes to your Home Screen first, then turn this on here.";
const UNSUPPORTED = "This browser cannot show notifications.";
const HELP = "Choose whether this browser can receive booking updates.";

/*
 * The browser facts are read through a store, not an effect. The store's snapshot is a string, so React
 * sees the same value between renders; the server snapshot is null, so the first render and hydration
 * show "Loading…".
 */
function noSubscribe(): () => void {
  return () => undefined;
}

function factsKey(): string {
  return JSON.stringify(readBrowserFacts());
}

function parseFacts(key: string): BrowserFacts {
  return JSON.parse(key) as BrowserFacts;
}

export function BrowserPushCard({
  appId,
  active,
  localhost,
}: {
  appId: string;
  active: number;
  localhost: boolean;
}) {
  const key = useSyncExternalStore(noSubscribe, factsKey, () => null);
  const facts = useMemo(() => (key === null ? null : parseFacts(key)), [key]);
  const state = browserState(facts);

  const [checked, setChecked] = useState<boolean | null>(() => initialChecked(active));
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const subscriptionRef = useRef<string | null>(null);

  // A guest with a subscription: read this browser's state once the SDK is ready.
  useEffect(() => {
    if (!shouldLoadSdk(active, false)) return;
    requestSdk();
    let cancelled = false;
    ensureOneSignal(appId, localhost)
      .then((sdk) => {
        if (cancelled) return;
        subscriptionRef.current = currentSubscriptionId(sdk);
        setChecked(subscriptionRef.current !== null);
      })
      .catch(() => {
        if (!cancelled) setChecked(false);
      });
    return () => {
      cancelled = true;
    };
  }, [active, appId, localhost]);

  const enable = useCallback(async () => {
    setPending(true);
    setError(null);
    setNotice(null);
    let sdk: OneSignalSdk | null = null;
    let subscriptionId: string | null = null;
    try {
      sdk = getLoadedOneSignal();
      if (sdk === null) {
        // Loading the SDK requires a network round trip and loses the original click gesture. Warm
        // it on the first press; a second press requests permission synchronously from the click.
        requestSdk();
        sdk = await ensureOneSignal(appId, localhost);
        if (Notification.permission === "default") {
          setNotice(SDK_READY);
          return;
        }
      }
      if (Notification.permission === "denied") {
        setError(BLOCKED);
        return;
      }
      // Call both before the first await so browsers still see the user's gesture. When permission
      // is already granted, no prompt is needed and the first tap can finish the subscription.
      const consent = sdk.setConsentGiven(true);
      const permission =
        Notification.permission === "default" ? sdk.Notifications.requestPermission() : null;
      await consent;
      if (permission !== null) await permission;
      if (Notification.permission !== "granted") {
        setError(BLOCKED);
        return;
      }
      await sdk.User.PushSubscription.optIn();
      subscriptionId = await waitForPushSubscriptionId(sdk);
      const result = await subscribePushAction(subscriptionId);
      if (!result.ok) {
        await sdk.User.PushSubscription.optOut().catch(() => undefined);
        await unsubscribePushAction(subscriptionId).catch(() => undefined);
        setError(result.error);
        return;
      }
      subscriptionRef.current = subscriptionId;
      setChecked(true);
      toastManager.add({ title: "Saved.", type: "success" });
    } catch {
      if (sdk !== null) await sdk.User.PushSubscription.optOut().catch(() => undefined);
      if (subscriptionId !== null)
        await unsubscribePushAction(subscriptionId).catch(() => undefined);
      setError(ENABLE_FAILED);
    } finally {
      setPending(false);
    }
  }, [appId, localhost]);

  const disable = useCallback(async () => {
    setPending(true);
    setError(null);
    try {
      const sdk = await ensureOneSignal(appId, localhost);
      const id = subscriptionRef.current ?? sdk.User.PushSubscription.id;
      await sdk.User.PushSubscription.optOut();
      if (id) {
        const result = await unsubscribePushAction(id);
        if (!result.ok) {
          setError(result.error);
          return;
        }
      }
      subscriptionRef.current = null;
      setChecked(false);
      toastManager.add({ title: "Saved.", type: "success" });
    } catch {
      setError(DISABLE_FAILED);
    } finally {
      setPending(false);
    }
  }, [appId, localhost]);

  const onCheckedChange = useCallback(
    (next: boolean) => {
      const decision = pressDecision(checked === true, next);
      if (decision === "subscribe") void enable();
      if (decision === "unsubscribe") void disable();
    },
    [checked, disable, enable],
  );

  const loading = switchState(checked) === "loading";

  return (
    <Card size="sm" className="flex min-w-0 flex-col gap-4">
      <div className="flex min-w-0 flex-wrap items-center justify-between gap-4">
        <div className="min-w-0 flex-1">
          <h2 className="m-0 font-sans text-subheading font-medium text-ink">
            Browser notifications
          </h2>
          <p className="m-0 mt-1 max-w-[60ch] font-sans text-body-sm text-slate">{HELP}</p>
        </div>
        {state === "ready" ? (
          loading ? (
            <span className="font-mono text-caption text-slate">Loading…</span>
          ) : (
            <Switch
              aria-label="Notifications in this browser"
              checked={checked === true}
              disabled={pending}
              onCheckedChange={onCheckedChange}
            />
          )
        ) : null}
      </div>
      {state === "loading" ? (
        <span className="font-mono text-caption text-slate">Loading…</span>
      ) : null}
      {state === "unsupported" ? (
        <p className="m-0 font-sans text-body-sm text-slate">{UNSUPPORTED}</p>
      ) : null}
      {state === "ios-not-installed" ? (
        <p className="m-0 font-sans text-body-sm text-slate">{IOS_NOT_INSTALLED}</p>
      ) : null}
      {state === "blocked" ? (
        <p className="m-0 font-sans text-body-sm text-slate">{BLOCKED}</p>
      ) : null}
      {error ? (
        <p role="alert" className="m-0 font-sans text-body-sm text-danger">
          {error}
        </p>
      ) : null}
      {notice ? (
        <p role="status" className="m-0 font-sans text-body-sm text-slate">
          {notice}
        </p>
      ) : null}
    </Card>
  );
}
