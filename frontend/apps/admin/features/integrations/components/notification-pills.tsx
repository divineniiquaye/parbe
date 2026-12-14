import { cn } from "@superhost/ui";
import type { DeliveredVia, NotificationStatus, RouteStatus } from "@superhost/validation";

import { type PillTone, STATUS_PILL, VIA_LABEL } from "../delivery-log";
import { EFFECTIVE_LABEL, effectiveTone, type EffectiveTone } from "../overview";

/*
 * The notification pills of design-tokens.md §9.1. The shared StatusPill has no notification domains yet, so these
 * use the same token classes as its styles (`packages/ui` is not this card's path; the gap is in requests-L13.md).
 */

const BASE =
  "inline-flex items-center gap-1.5 whitespace-nowrap rounded-tag px-3 py-1 font-mono text-caption uppercase";

const TONE_CLASS: Record<PillTone | EffectiveTone, string> = {
  sandy: "bg-sandy text-ink",
  ink: "bg-ink text-paper",
  clay: "bg-clay text-paper",
  danger: "bg-danger text-paper",
  outline: "border-[1.5px] border-ink bg-transparent text-ink",
  muted: "border border-mortar bg-mist text-slate",
  provider: "bg-sandy text-ink",
  log: "border border-mortar bg-mist text-slate",
  off: "border-[1.5px] border-ink bg-transparent text-ink",
};

export function NotificationStatusPill({ status }: { status: NotificationStatus }) {
  const { label, tone } = STATUS_PILL[status];
  return <span className={cn(BASE, TONE_CLASS[tone])}>{label}</span>;
}

export function ViaTag({ via }: { via: DeliveredVia }) {
  return (
    <span className="inline-flex items-center rounded-tag bg-mist px-2 py-0.5 font-mono text-caption uppercase text-slate">
      {VIA_LABEL[via]}
    </span>
  );
}

export function EffectivePill({ effective }: { effective: RouteStatus["effective"] }) {
  const label =
    effective === "log" ? "LOG MODE" : effective === "off" ? "OFF" : EFFECTIVE_LABEL[effective];
  return <span className={cn(BASE, TONE_CLASS[effectiveTone(effective)])}>{label}</span>;
}
