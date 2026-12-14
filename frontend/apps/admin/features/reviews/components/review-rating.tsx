import { Star } from "lucide-react";

import { StatusPill } from "@superhost/ui";
import type { PublicPropertyBadge, ReviewSummary } from "@superhost/validation";

/*
 * The rating lines of the admin review surfaces (design-tokens.md §8.8, §8.7). The star is
 * decorative; the numbers carry the meaning and are mono, as on the website. A property with no
 * published reviews says so in slate rather than showing a zero.
 */

export function OverallRating({ score }: { score: number }) {
  return (
    <p className="m-0 flex items-center gap-1.5 font-sans text-body-sm text-ink">
      <Star
        aria-hidden="true"
        size={16}
        strokeWidth={1.5}
        fill="currentColor"
        className="shrink-0 text-ink"
      />
      <span className="font-mono">{score}</span>
      <span className="sr-only"> out of 5</span>
    </p>
  );
}

export function PropertyRating({ summary }: { summary: ReviewSummary }) {
  if (summary.average === null) {
    return <p className="m-0 font-sans text-body-sm text-slate">No published reviews</p>;
  }
  return (
    <p className="m-0 flex flex-wrap items-center gap-1.5 font-sans text-body-sm text-ink">
      <Star
        aria-hidden="true"
        size={16}
        strokeWidth={1.5}
        fill="currentColor"
        className="shrink-0 text-ink"
      />
      <span className="font-mono">{summary.average.toFixed(1)}</span>
      <span aria-hidden="true">·</span>
      <span className="font-mono">{summary.count}</span>
      <span className="sr-only">{summary.count === 1 ? " review" : " reviews"}</span>
    </p>
  );
}

export function PropertyBadgePill({ badge }: { badge: PublicPropertyBadge | null }) {
  if (!badge) return null;
  return <StatusPill domain="property.badge" status={badge} />;
}
