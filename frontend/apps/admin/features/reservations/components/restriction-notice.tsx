import { cn, StatusPill } from "@superhost/ui";
import type { GuestRestrictionKind } from "@superhost/validation";

import { restrictionSentence } from "../restriction";

/*
 * A guest restriction on a staff stay view (design-tokens.md §8.8, api.md §22.4). The pill carries
 * the word; the mist banner repeats the stay rule in a sentence. Never shown to guests, and nothing
 * here acts on the restriction: existing bookings are never cancelled automatically.
 */

export function GuestRestrictionPill({ kind }: { kind: GuestRestrictionKind | null | undefined }) {
  if (!kind) return null;
  return <StatusPill domain="guest.restriction" status={kind} />;
}

export function RestrictionNotice({
  kind,
  className,
}: {
  kind: GuestRestrictionKind | null | undefined;
  className?: string;
}) {
  if (!kind) return null;
  return (
    <div
      role="note"
      className={cn(
        "flex min-w-0 flex-wrap items-start gap-3 rounded-card-sm bg-mist p-4",
        className,
      )}
    >
      <StatusPill domain="guest.restriction" status={kind} />
      <p className="m-0 min-w-0 flex-1 basis-56 font-sans text-body-sm text-ink">
        {restrictionSentence(kind)}
      </p>
    </div>
  );
}
