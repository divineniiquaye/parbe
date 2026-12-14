import { VISIT_REFERRER_MAX } from "./limits.ts";
import { normaliseVisitPath } from "./path.ts";

/*
 * The client half of the first-party visit count (`api.md` §27, `data-model.md` §10.9): one
 * `navigator.sendBeacon` per route change to our own origin. No cookie, no `localStorage`, no
 * `sessionStorage`, no third-party script; the body is only the normalised path and the referrer,
 * and Global Privacy Control or Do Not Track stops it before it is built.
 */

export const VISIT_ENDPOINT = "/api/visit";

export interface PrivacyNavigator {
  globalPrivacyControl?: boolean;
  doNotTrack?: string | null;
  sendBeacon?: (url: string, data?: BodyInit | null) => boolean;
}

export function prefersNoTracking(navigator: PrivacyNavigator): boolean {
  return navigator.globalPrivacyControl === true || navigator.doNotTrack === "1";
}

export function visitBeaconPayload(pathname: string, referrer: string): string {
  return JSON.stringify({
    path: normaliseVisitPath(pathname),
    referrer: referrer.slice(0, VISIT_REFERRER_MAX),
  });
}

export interface BeaconEnvironment {
  pathname: string;
  referrer: string;
  navigator: PrivacyNavigator;
}

export function sendVisitBeacon(env: BeaconEnvironment): boolean {
  if (prefersNoTracking(env.navigator)) return false;
  const send = env.navigator.sendBeacon;
  if (typeof send !== "function") return false;
  const body = visitBeaconPayload(env.pathname, env.referrer);
  try {
    return send.call(env.navigator, VISIT_ENDPOINT, new Blob([body], { type: "application/json" }));
  } catch {
    return false;
  }
}
