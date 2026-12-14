import { unsubscribePushAction } from "./actions.ts";
import { type BrowserFacts, isIos } from "./push.ts";
import { releaseWithin } from "./sign-out.ts";

/*
 * The browser's half of web push (providers.md §11.5). The OneSignal Web SDK is requested only when a
 * guest has an active subscription on this account or presses the switch (`shouldLoadSdk`). The
 * loader component renders the script after a request; this module initialises the SDK once with the
 * website App ID the API returns, and then drives it through the deferred queue. The browser never
 * calls OneSignal's REST API and never holds an App API key; a subscription id reaches our API only
 * through a server action.
 */

export const ONESIGNAL_SDK_SRC = "https://cdn.onesignal.com/sdks/web/v16/OneSignalSDK.page.js";

const INIT_TIMEOUT_MS = 15_000;
const SUBSCRIPTION_TIMEOUT_MS = 15_000;

type PushSubscriptionChange = {
  current: {
    id: string | null | undefined;
    optedIn: boolean;
  };
};
type PushSubscriptionChangeListener = (event: PushSubscriptionChange) => void;

export interface OneSignalSdk {
  init(options: Record<string, unknown>): Promise<void>;
  setConsentGiven(consent: boolean): Promise<void>;
  Notifications: { requestPermission(): Promise<unknown> };
  User: {
    PushSubscription: {
      id: string | undefined;
      optedIn: boolean;
      optIn(): Promise<void>;
      optOut(): Promise<void>;
      addEventListener(event: "change", listener: PushSubscriptionChangeListener): void;
      removeEventListener(event: "change", listener: PushSubscriptionChangeListener): void;
    };
  };
}

type DeferredCallback = (sdk: OneSignalSdk) => unknown;

interface OneSignalWindow extends Window {
  OneSignalDeferred?: DeferredCallback[];
}

/* The request store: the loader renders the script once anything asks for the SDK. */
const requestListeners = new Set<() => void>();
let requested = false;

export function requestSdk(): void {
  if (requested) return;
  requested = true;
  for (const listener of requestListeners) listener();
}

export function subscribeSdkRequest(listener: () => void): () => void {
  requestListeners.add(listener);
  return () => {
    requestListeners.delete(listener);
  };
}

export function isSdkRequested(): boolean {
  return requested;
}

let ready: Promise<OneSignalSdk> | null = null;
let loaded: OneSignalSdk | null = null;

export function ensureOneSignal(appId: string, localhost: boolean): Promise<OneSignalSdk> {
  if (ready) return ready;
  const attempt = new Promise<OneSignalSdk>((resolve, reject) => {
    const timer = window.setTimeout(
      () => reject(new Error("OneSignal did not load.")),
      INIT_TIMEOUT_MS,
    );
    const win = window as OneSignalWindow;
    win.OneSignalDeferred ??= [];
    win.OneSignalDeferred.push(async (sdk) => {
      try {
        await sdk.init({
          appId,
          requiresUserPrivacyConsent: true,
          autoResubscribe: true,
          notifyButton: { enable: false },
          promptOptions: { slidedown: { prompts: [] } },
          serviceWorkerPath: "OneSignalSDKWorker.js",
          allowLocalhostAsSecureOrigin: localhost,
        });
        window.clearTimeout(timer);
        loaded = sdk;
        resolve(sdk);
      } catch (error) {
        window.clearTimeout(timer);
        reject(error);
      }
    });
  });
  ready = attempt.catch((error: unknown) => {
    ready = null;
    throw error;
  });
  return ready;
}

export function readBrowserFacts(): BrowserFacts {
  const supported = "Notification" in window && "serviceWorker" in navigator;
  const standalone =
    (navigator as Navigator & { standalone?: boolean }).standalone === true ||
    window.matchMedia("(display-mode: standalone)").matches;
  return {
    supported,
    ios: isIos(navigator.userAgent, navigator.maxTouchPoints),
    standalone,
    permission: supported ? Notification.permission : "unsupported",
  };
}

export async function releaseBrowserPushForSignOut(): Promise<void> {
  const sdk = loaded;
  if (!sdk) return;
  let subscriptionId: string | null = null;
  try {
    subscriptionId = sdk.User.PushSubscription.id ?? null;
  } catch {
    subscriptionId = null;
  }
  await releaseWithin({
    subscriptionId,
    optOut: () => sdk.User.PushSubscription.optOut(),
    revoke: (id) => unsubscribePushAction(id),
  });
}

export function currentSubscriptionId(sdk: OneSignalSdk): string | null {
  const subscribed = sdk.User.PushSubscription.optedIn === true;
  const granted = typeof Notification !== "undefined" && Notification.permission === "granted";
  const id = sdk.User.PushSubscription.id;
  return subscribed && granted && typeof id === "string" && id.length > 0 ? id : null;
}

export function getLoadedOneSignal(): OneSignalSdk | null {
  return loaded;
}

export function waitForPushSubscriptionId(sdk: OneSignalSdk): Promise<string> {
  const push = sdk.User.PushSubscription;
  const currentId = (): string | null => {
    const id = push.id;
    return push.optedIn && typeof id === "string" && id.length > 0 ? id : null;
  };

  const current = currentId();
  if (current !== null) return Promise.resolve(current);

  return new Promise<string>((resolve, reject) => {
    let settled = false;
    let timer: number | null = null;
    const finish = (id: string | null) => {
      if (settled) return;
      settled = true;
      if (timer !== null) window.clearTimeout(timer);
      push.removeEventListener("change", onChange);
      if (id === null) reject(new Error("OneSignal subscription id was not available."));
      else resolve(id);
    };
    const onChange: PushSubscriptionChangeListener = (event) => {
      const id = event.current.id ?? currentId();
      if (event.current.optedIn && typeof id === "string" && id.length > 0) finish(id);
    };

    timer = window.setTimeout(() => finish(null), SUBSCRIPTION_TIMEOUT_MS);
    push.addEventListener("change", onChange);
    const latest = currentId();
    if (latest !== null) finish(latest);
  });
}
