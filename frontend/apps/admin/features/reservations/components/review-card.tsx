import { Star } from "lucide-react";

import { formatInstant } from "@/lib/dates";
import { Button, Card, MonoLabel, SectionHeading, StatusPill } from "@superhost/ui";
import type { ReservationReview, ReviewRequest, StaffReview } from "@superhost/validation";

import { requestableChannels, reviewRequestBlocker } from "../review-request";
import { RequestReviewDialog } from "./request-review-dialog";

/*
 * The Review card on one stay (design-tokens.md §8.8, api.md §25.1): the review itself when it has
 * arrived, every request already sent with its delivery pills, and one button that opens the
 * request dialog. The button is disabled with the reason when the stay cannot be reviewed or the
 * guest has no contact; the API checks the same rules again.
 */

const CARD_HEADING = "text-subheading-lg md:text-subheading-lg";
const CATEGORY_LABELS: readonly { key: keyof StaffReview["ratings"]; label: string }[] = [
  { key: "cleanliness", label: "Cleanliness" },
  { key: "accuracy", label: "Accuracy" },
  { key: "communication", label: "Communication" },
  { key: "location", label: "Location" },
  { key: "value", label: "Value" },
];

function Overall({ score }: { score: number }) {
  return (
    <span className="inline-flex items-center gap-1.5 font-sans text-body-sm text-ink">
      <Star
        aria-hidden="true"
        size={16}
        strokeWidth={1.5}
        fill="currentColor"
        className="shrink-0 text-ink"
      />
      <span className="font-mono">{score}</span>
      <span className="sr-only"> out of 5</span>
    </span>
  );
}

function ReviewSummary({ review, timeZone }: { review: StaffReview; timeZone: string }) {
  return (
    <div className="flex min-w-0 flex-col gap-3 rounded-card-sm bg-mist p-4">
      <div className="flex flex-wrap items-center gap-x-3 gap-y-2">
        <p className="m-0 break-words font-sans text-body font-medium text-ink">
          {review.displayName}
        </p>
        <Overall score={review.overall} />
        <StatusPill domain="review.status" status={review.status} />
        <MonoLabel>{formatInstant(review.submittedAt, timeZone)}</MonoLabel>
      </div>
      {review.comment ? (
        <p className="m-0 whitespace-pre-line break-words font-sans text-body-sm text-ink">
          {review.comment}
        </p>
      ) : (
        <p className="m-0 font-sans text-body-sm text-slate">No comment.</p>
      )}
      <dl className="m-0 grid grid-cols-[repeat(2,minmax(0,1fr))] gap-x-4 gap-y-2 sm:grid-cols-[repeat(5,minmax(0,1fr))]">
        {CATEGORY_LABELS.map((category) => (
          <div key={category.key} className="min-w-0">
            <dt>
              <MonoLabel>{category.label}</MonoLabel>
            </dt>
            <dd className="m-0 font-mono text-body-sm text-ink">
              {review.ratings[category.key]}
              <span className="sr-only"> out of 5</span>
            </dd>
          </div>
        ))}
      </dl>
    </div>
  );
}

function RequestLine({ request, timeZone }: { request: ReviewRequest; timeZone: string }) {
  return (
    <li className="flex min-w-0 flex-col gap-2 border-t border-mortar py-4 first:border-t-0 first:pt-0 last:pb-0">
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
        <p className="m-0 font-sans text-body-sm font-medium text-ink">
          {request.kind === "manual" ? "Manual request" : "Automatic request"}
        </p>
        {request.requestedBy ? (
          <p className="m-0 break-words font-sans text-body-sm text-slate">
            by {request.requestedBy.name}
          </p>
        ) : null}
        <MonoLabel>{formatInstant(request.createdAt, timeZone)}</MonoLabel>
      </div>
      <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
        {request.emailStatus ? (
          <span className="inline-flex items-center gap-2">
            <MonoLabel>Email</MonoLabel>
            <StatusPill domain="notification.status" status={request.emailStatus} />
          </span>
        ) : null}
        {request.smsStatus ? (
          <span className="inline-flex items-center gap-2">
            <MonoLabel>SMS</MonoLabel>
            <StatusPill domain="notification.status" status={request.smsStatus} />
          </span>
        ) : null}
        {request.emailStatus === null && request.smsStatus === null ? (
          <p className="m-0 font-sans text-body-sm text-slate">No delivery recorded.</p>
        ) : null}
      </div>
    </li>
  );
}

export function ReservationReviewCard({
  reservationId,
  data,
  timeZone,
}: {
  reservationId: string;
  data: ReservationReview;
  timeZone: string;
}) {
  const blocker = reviewRequestBlocker(data);
  const channels = requestableChannels(data.contacts);

  return (
    <Card size="sm" className="flex min-w-0 flex-col gap-5">
      <SectionHeading as="h2" className={CARD_HEADING}>
        Review
      </SectionHeading>

      {data.review ? (
        <ReviewSummary review={data.review} timeZone={timeZone} />
      ) : (
        <p className="m-0 font-sans text-body-sm text-slate">
          No review yet. One request opens a private link the guest can use without signing in.
        </p>
      )}

      <section aria-labelledby="review-requests-heading" className="flex min-w-0 flex-col gap-3">
        <MonoLabel id="review-requests-heading" className="text-ink">
          Request history
        </MonoLabel>
        {data.requests.length > 0 ? (
          <ul className="m-0 flex list-none flex-col p-0">
            {data.requests.map((request) => (
              <RequestLine key={request.id} request={request} timeZone={timeZone} />
            ))}
          </ul>
        ) : (
          <p className="m-0 font-sans text-body-sm text-slate">No review requests yet.</p>
        )}
      </section>

      {blocker ? (
        <div className="flex flex-col gap-2">
          <Button type="button" disabled aria-describedby="review-request-reason">
            Request a review
          </Button>
          <p id="review-request-reason" className="m-0 font-sans text-body-sm text-slate">
            {blocker}
          </p>
        </div>
      ) : (
        <RequestReviewDialog
          reservationId={reservationId}
          channels={channels}
          contacts={data.contacts}
        />
      )}
    </Card>
  );
}
