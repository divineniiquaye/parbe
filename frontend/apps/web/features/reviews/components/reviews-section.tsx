"use client";

import { Star } from "lucide-react";
import { type CSSProperties, useCallback, useState, useTransition } from "react";

import { Button, MonoLabel } from "@superhost/ui";
import type { PublicPropertyRating, PublicReview } from "@superhost/validation";

import { loadMoreReviewsAction } from "../actions";
import { averageLabel, REVIEW_CATEGORIES, reviewsCountLabel, stayMonthLabel } from "../format";

/*
 * The property page's Reviews section (design-tokens.md §8.7): the averages, five category bars,
 * the six newest reviews and "Show more reviews", which loads ten older ones through a server
 * action. Only published reviews reach this component (api.md §25.3); their public fields are
 * display name, month, overall and comment.
 */

const BAR_WIDTH: Record<number, CSSProperties> = Object.fromEntries(
  Array.from({ length: 41 }, (_, tenths) => [tenths, { width: `${(tenths / 40) * 100}%` }]),
);

function barWidth(value: number): CSSProperties {
  const tenths = Math.round(Math.min(Math.max(value / 5, 0), 1) * 40);
  return BAR_WIDTH[tenths] ?? BAR_WIDTH[0] ?? {};
}

function reviewKey(review: PublicReview, seen: Map<string, number>): string {
  const base = `${review.displayName}|${review.stayMonth}|${review.overall}|${review.comment.slice(0, 40)}`;
  const occurrence = seen.get(base) ?? 0;
  seen.set(base, occurrence + 1);
  return `${base}#${occurrence}`;
}

function CategoryBars({ rating }: { rating: PublicPropertyRating }) {
  return (
    <ul className="m-0 flex list-none flex-col gap-3 p-0">
      {REVIEW_CATEGORIES.map((category) => {
        const value = rating.categories[category.key];
        return (
          <li key={category.key} className="flex flex-col gap-1">
            <div className="flex items-baseline justify-between gap-3">
              <span className="font-sans text-body-sm text-ink">{category.label}</span>
              <span className="font-mono text-caption text-ink">{value.toFixed(1)}</span>
            </div>
            <div
              role="meter"
              aria-label={category.label}
              aria-valuemin={0}
              aria-valuemax={5}
              aria-valuenow={value}
              className="h-1.5 w-full overflow-hidden rounded-pill bg-mist"
            >
              <div className="h-full rounded-pill bg-ink" style={barWidth(value)} />
            </div>
          </li>
        );
      })}
    </ul>
  );
}

export function ReviewsSection({
  propertySlug,
  rating,
  initialReviews,
  initialCursor,
}: {
  propertySlug: string;
  rating: PublicPropertyRating | null;
  initialReviews: PublicReview[];
  initialCursor: string | null;
}) {
  const [reviews, setReviews] = useState<PublicReview[]>(initialReviews);
  const [cursor, setCursor] = useState<string | null>(initialCursor);
  const [error, setError] = useState<string | null>(null);
  const [pending, startTransition] = useTransition();

  const loadMore = useCallback(() => {
    if (!cursor) return;
    startTransition(async () => {
      const result = await loadMoreReviewsAction(propertySlug, cursor);
      if (result.ok) {
        setReviews((current) => [...current, ...result.page.data]);
        setCursor(result.page.nextCursor);
        setError(null);
      } else {
        setError(result.error);
      }
    });
  }, [cursor, propertySlug]);

  const seen = new Map<string, number>();

  return (
    <section aria-labelledby="reviews-heading" className="flex flex-col gap-6">
      <div className="flex flex-col gap-2">
        <MonoLabel>GUEST REVIEWS</MonoLabel>
        <h2 id="reviews-heading" className="sr-only">
          Guest reviews
        </h2>
      </div>

      {rating === null ? (
        <p className="m-0 font-sans text-body text-slate">No reviews yet.</p>
      ) : (
        <>
          <div className="flex flex-col gap-6">
            <div className="flex flex-wrap items-end gap-x-4 gap-y-1">
              <p className="m-0 font-display text-heading-lg leading-[0.9] tracking-[-0.03em] text-ink">
                {averageLabel(rating.average)}
              </p>
              <p className="m-0 font-sans text-body text-slate">
                out of 5 · {reviewsCountLabel(rating.count)}
              </p>
            </div>
            <CategoryBars rating={rating} />
          </div>

          {reviews.length > 0 ? (
            <ul className="m-0 flex list-none flex-col gap-6 p-0">
              {reviews.map((review) => (
                <li
                  key={reviewKey(review, seen)}
                  className="flex flex-col gap-2 border-b border-mortar pb-6 last:border-0 last:pb-0"
                >
                  <div className="flex flex-wrap items-baseline justify-between gap-x-3 gap-y-1">
                    <p className="m-0 font-sans text-body font-medium text-ink">
                      {review.displayName}
                    </p>
                    <p className="m-0 font-mono text-caption uppercase text-slate">
                      {stayMonthLabel(review.stayMonth)}
                    </p>
                  </div>
                  <p className="m-0 flex items-center gap-1 font-mono text-caption text-ink">
                    <Star
                      aria-hidden="true"
                      size={14}
                      strokeWidth={1.5}
                      fill="currentColor"
                      className="shrink-0 text-ink"
                    />
                    <span className="sr-only">Rated </span>
                    {review.overall}
                    <span className="sr-only"> out of 5</span>
                  </p>
                  {review.comment.trim().length > 0 ? (
                    <p className="m-0 max-w-[68ch] whitespace-pre-line font-sans text-body leading-[1.5] text-slate">
                      {review.comment}
                    </p>
                  ) : null}
                </li>
              ))}
            </ul>
          ) : null}

          {cursor ? (
            <div className="flex flex-col items-start gap-2">
              <Button type="button" variant="ghost" loading={pending} onClick={loadMore}>
                Show more reviews
              </Button>
              {error ? (
                <p role="alert" className="m-0 font-sans text-body-sm text-danger">
                  {error}
                </p>
              ) : null}
            </div>
          ) : null}
        </>
      )}
    </section>
  );
}
