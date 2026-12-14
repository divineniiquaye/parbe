import { Star } from "lucide-react";

import { cn } from "@superhost/ui";
import type { PublicRating } from "@superhost/validation";

import { averageLabel, reviewWord } from "../format";

export function RatingLine({ rating, className }: { rating: PublicRating; className?: string }) {
  return (
    <p
      className={cn(
        "m-0 flex flex-wrap items-center gap-1.5 font-sans text-body-sm text-ink",
        className,
      )}
    >
      <Star
        aria-hidden="true"
        size={16}
        strokeWidth={1.5}
        fill="currentColor"
        className="shrink-0 text-ink"
      />
      <span className="font-mono">{averageLabel(rating.average)}</span>
      <span aria-hidden="true">·</span>
      <span className="font-mono">{rating.count}</span>
      <span>{reviewWord(rating.count)}</span>
    </p>
  );
}
