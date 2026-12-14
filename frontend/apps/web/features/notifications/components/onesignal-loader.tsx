"use client";

import Script from "next/script";
import { useSyncExternalStore } from "react";

import { isSdkRequested, ONESIGNAL_SDK_SRC, subscribeSdkRequest } from "../onesignal-browser.ts";

/*
 * The one place the OneSignal page script is requested (providers.md §11.5). It renders only after a
 * request: a guest with an active subscription on this account, or a press of the Browser notifications
 * switch. The bell, which mounts it, exists only for a signed-in guest, so a visitor who is signed out
 * never gets the script.
 */
export function OneSignalLoader() {
  const requested = useSyncExternalStore(subscribeSdkRequest, isSdkRequested, () => false);
  return requested ? <Script src={ONESIGNAL_SDK_SRC} strategy="lazyOnload" /> : null;
}
