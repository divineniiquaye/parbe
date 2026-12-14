import type { PushStatus } from "./types.ts";

/*
 * Browser push on the website (providers.md §11.5, design-tokens.md §9.5). These rules decide what
 * the card shows and when the OneSignal SDK may load; the browser code in `onesignal-browser.ts` only
 * acts on them. Nothing here turns push on: only a press of the switch does (`pressDecision`).
 */

export function shouldLoadSdk(active: number, pressed: boolean): boolean {
  return pressed || active > 0;
}

export function pushCardVisible(status: PushStatus): boolean {
  return status.available && status.appId !== null;
}

export function pressDecision(
  wasOn: boolean,
  nowOn: boolean,
): "subscribe" | "unsubscribe" | "none" {
  if (!wasOn && nowOn) return "subscribe";
  if (wasOn && !nowOn) return "unsubscribe";
  return "none";
}

export function initialChecked(active: number): boolean | null {
  return active > 0 ? null : false;
}

export type SwitchState = "loading" | "on" | "off";

export function switchState(checked: boolean | null): SwitchState {
  if (checked === null) return "loading";
  return checked ? "on" : "off";
}

export type BrowserFacts = {
  supported: boolean;
  ios: boolean;
  standalone: boolean;
  permission: "default" | "granted" | "denied" | "unsupported";
};

export type BrowserState = "loading" | "unsupported" | "ios-not-installed" | "blocked" | "ready";

export function browserState(facts: BrowserFacts | null): BrowserState {
  if (facts === null) return "loading";
  if (facts.ios && !facts.standalone) return "ios-not-installed";
  if (!facts.supported || facts.permission === "unsupported") return "unsupported";
  if (facts.permission === "denied") return "blocked";
  return "ready";
}

export function isIos(userAgent: string, maxTouchPoints: number): boolean {
  if (/iPhone|iPad|iPod/.test(userAgent)) return true;
  return /Macintosh/.test(userAgent) && maxTouchPoints > 1;
}
