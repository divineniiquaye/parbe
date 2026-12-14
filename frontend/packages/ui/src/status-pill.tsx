import type { HTMLAttributes, Ref } from "react";

import { cn } from "./cn";

/*
 * Status pills for the domains the starter uses. To add one: extend `StatusDomain` and
 * `TypedStatusValues`, then give each value a style in `STYLE`. The label is the value with
 * underscores read as spaces.
 */

export type StatusDomain = "member.role" | "invitation.status";

export type MemberRoleStatus = "owner" | "admin" | "member";
export type InvitationStatusValue = "pending" | "accepted" | "revoked";

interface TypedStatusValues {
  "member.role": MemberRoleStatus;
  "invitation.status": InvitationStatusValue;
}

export type StatusFor<D extends StatusDomain> = D extends keyof TypedStatusValues
  ? TypedStatusValues[D]
  : string;

type PillStyle = "sandy" | "terracotta" | "clay" | "ink" | "muted" | "outline" | "danger";

const STYLE: Record<StatusDomain, Record<string, PillStyle>> = {
  "member.role": { owner: "ink", admin: "terracotta", member: "outline" },
  "invitation.status": { pending: "outline", accepted: "sandy", revoked: "muted" },
};

const STYLE_CLASS: Record<PillStyle, string> = {
  sandy: "bg-sandy text-ink",
  terracotta: "bg-terracotta text-ink",
  clay: "bg-clay text-paper",
  ink: "bg-ink text-paper",
  muted: "border border-mortar bg-mist text-slate",
  outline: "border-[1.5px] border-ink bg-transparent text-ink",
  danger: "bg-danger text-paper",
};

export interface StatusPillProps<
  D extends StatusDomain = StatusDomain,
> extends HTMLAttributes<HTMLSpanElement> {
  domain: D;
  status: StatusFor<D>;
  dot?: boolean;
  detail?: string;
  ref?: Ref<HTMLSpanElement>;
}

export function StatusPill<D extends StatusDomain>({
  domain,
  status,
  dot = false,
  detail,
  className,
  ref,
  ...rest
}: StatusPillProps<D>) {
  const value = String(status);
  const style: PillStyle = STYLE[domain][value] ?? "muted";
  return (
    <span
      ref={ref}
      data-status-style={style}
      className={cn(
        "inline-flex items-center gap-1.5 whitespace-nowrap rounded-tag px-3 py-1 font-mono text-caption uppercase",
        STYLE_CLASS[style],
        className,
      )}
      {...rest}
    >
      {dot ? <span aria-hidden="true" className="size-2 rounded-full bg-current" /> : null}
      {value.replaceAll("_", " ")}
      {detail ? <span>{detail}</span> : null}
    </span>
  );
}
