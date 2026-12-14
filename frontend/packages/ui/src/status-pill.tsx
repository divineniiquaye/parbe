import type { HTMLAttributes, Ref } from "react";

import { cn } from "./cn";

export type StatusDomain =
  | "listing.status"
  | "reservation.status"
  | "calendar.source"
  | "cleaning.status"
  | "ticket.status"
  | "ticket.priority"
  | "member.role"
  | "ical.sync"
  | "provider"
  | "notification.status"
  | "guest.booking"
  | "guest.restriction"
  | "guest.likelihood"
  | "review.status"
  | "property.badge"
  | "chat.conversation"
  | "payment.attempt"
  | "refund.status";

export type GuestRestriction = "suspended" | "banned" | "none";
export type GuestLikelihood = "high" | "medium" | "low";
export type ReviewStatus = "published" | "hidden";
export type PropertyBadge = "guest_choice" | "second_favourite" | "third_favourite";
export type ChatConversationStatus = "waiting" | "open" | "closed";
export type PaymentAttemptStatus = "initialized" | "paid" | "failed" | "abandoned";
export type RefundStatus = "pending" | "processed" | "failed";

interface TypedStatusValues {
  "guest.restriction": GuestRestriction;
  "guest.likelihood": GuestLikelihood;
  "review.status": ReviewStatus;
  "property.badge": PropertyBadge;
  "chat.conversation": ChatConversationStatus;
  "payment.attempt": PaymentAttemptStatus;
  "refund.status": RefundStatus;
}

export type StatusFor<D extends StatusDomain> = D extends keyof TypedStatusValues
  ? TypedStatusValues[D]
  : string;

type PillStyle = "sandy" | "terracotta" | "clay" | "ink" | "muted" | "outline" | "danger" | "none";

const STYLE: Record<StatusDomain, Record<string, PillStyle>> = {
  "listing.status": { active: "sandy", paused: "muted", draft: "outline" },
  "reservation.status": {
    tentative: "terracotta",
    confirmed: "sandy",
    checked_in: "ink",
    checked_out: "muted",
    cancelled: "muted",
    expired: "muted",
  },
  "calendar.source": { manual: "none", ical: "outline", website: "outline" },
  "cleaning.status": { scheduled: "outline", in_progress: "ink", done: "sandy", issue: "clay" },
  "ticket.status": { open: "outline", in_progress: "ink", waiting: "clay", resolved: "sandy" },
  "ticket.priority": { low: "muted", medium: "outline", high: "ink", urgent: "danger" },
  "member.role": {
    owner: "ink",
    admin: "terracotta",
    manager: "outline",
    cleaner: "sandy",
    maintenance: "muted",
    support: "sandy",
  },
  "ical.sync": { ok: "sandy", error: "clay" },
  provider: { active: "sandy", not_configured: "muted", disabled: "muted", error: "danger" },
  "notification.status": {
    queued: "outline",
    sent: "sandy",
    failed: "danger",
    logged: "muted",
    skipped: "muted",
  },
  "guest.booking": {
    tentative: "terracotta",
    confirmed: "sandy",
    checked_in: "ink",
    checked_out: "muted",
    cancelled: "muted",
    expired: "muted",
  },
  "guest.restriction": { suspended: "clay", banned: "danger", none: "none" },
  "guest.likelihood": { high: "sandy", medium: "outline", low: "muted" },
  "review.status": { published: "sandy", hidden: "muted" },
  "property.badge": {
    guest_choice: "ink",
    second_favourite: "terracotta",
    third_favourite: "sandy",
  },
  "chat.conversation": { waiting: "clay", open: "outline", closed: "muted" },
  "payment.attempt": {
    initialized: "outline",
    paid: "sandy",
    failed: "danger",
    abandoned: "muted",
  },
  "refund.status": { pending: "outline", processed: "sandy", failed: "danger" },
};

const STYLE_CLASS: Record<Exclude<PillStyle, "none">, string> = {
  sandy: "bg-sandy text-ink",
  terracotta: "bg-terracotta text-ink",
  clay: "bg-clay text-paper",
  ink: "bg-ink text-paper",
  muted: "border border-mortar bg-mist text-slate",
  outline: "border-[1.5px] border-ink bg-transparent text-ink",
  danger: "bg-danger text-paper",
};

const LABEL: Partial<Record<StatusDomain, Record<string, string>>> = {
  "calendar.source": { ical: "ICAL", website: "WEB" },
  provider: { active: "live", not_configured: "log mode", disabled: "log mode" },
  "guest.booking": {
    tentative: "requested",
    confirmed: "confirmed",
    checked_in: "staying",
    checked_out: "completed",
    cancelled: "cancelled",
    expired: "expired",
  },
  "property.badge": {
    guest_choice: "guest choice",
    second_favourite: "2nd guest favourite",
    third_favourite: "3rd guest favourite",
  },
  "payment.attempt": { initialized: "started" },
  "refund.status": { pending: "refund pending", processed: "refunded", failed: "refund failed" },
};

function labelFor(domain: StatusDomain, status: string, source?: string): string {
  if (domain === "reservation.status" && status === "tentative" && source === "website") {
    return "request";
  }
  const override = LABEL[domain]?.[status];
  if (override) return override;
  if (domain === "ical.sync") return `sync ${status}`;
  return status.replaceAll("_", " ");
}

export interface StatusPillProps<
  D extends StatusDomain = StatusDomain,
> extends HTMLAttributes<HTMLSpanElement> {
  domain: D;
  status: StatusFor<D>;
  source?: string;
  dot?: boolean;
  detail?: string;
  ref?: Ref<HTMLSpanElement>;
}

export function StatusPill<D extends StatusDomain>({
  domain,
  status,
  source,
  dot = false,
  detail,
  className,
  ref,
  ...rest
}: StatusPillProps<D>) {
  const value = String(status);
  const style: PillStyle = STYLE[domain][value] ?? "muted";
  if (style === "none") return null;
  const cancelled = domain === "reservation.status" && value === "cancelled";
  const urgent = domain === "ticket.priority" && value === "urgent";
  const wrapped = domain === "guest.likelihood";
  const pill = (
    <span
      ref={wrapped ? undefined : ref}
      data-status-style={style}
      className={cn(
        "inline-flex items-center gap-1.5 whitespace-nowrap rounded-tag px-3 py-1 font-mono text-caption uppercase",
        STYLE_CLASS[style],
        cancelled && "line-through",
        wrapped ? undefined : className,
      )}
      {...(wrapped ? {} : rest)}
    >
      {dot || urgent ? (
        <span
          aria-hidden="true"
          className={urgent ? "leading-none" : "size-2 rounded-full bg-current"}
        >
          {urgent ? "●" : null}
        </span>
      ) : null}
      {labelFor(domain, value, source)}
      {detail ? <span>{detail}</span> : null}
    </span>
  );
  if (!wrapped) return pill;
  return (
    <span ref={ref} className={cn("inline-flex flex-wrap items-center gap-2", className)} {...rest}>
      {pill}
      <span className="font-mono text-caption uppercase text-slate">estimate</span>
    </span>
  );
}
