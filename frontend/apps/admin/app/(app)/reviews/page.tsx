import type { Metadata } from "next";
import Link from "next/link";

import {
  hasReviewFilters,
  HideReviewDialog,
  nextReviewHref,
  OverallRating,
  parseReviewFilters,
  PropertyTiles,
  reviewFilterQuery,
  type ReviewSummary,
  type StaffReview,
  UnhideReviewButton,
} from "@/features/reviews";
import { listReviews, reviewSummary } from "@/features/reviews/server";
import { FilterForm, ForbiddenState, PageHeader } from "@/features/shell";
import { formatInstant } from "@/lib/dates";
import { getOrg, getOrgContext } from "@/lib/org";
import { canSeeReviews } from "@/lib/roles";
import {
  Button,
  ButtonLink,
  EmptyState,
  Field,
  FieldLabel,
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
  StatusPill,
  Table,
  TCell,
  THead,
  TRow,
} from "@superhost/ui";

export const metadata: Metadata = { title: "Reviews" };

const STATUS_CHOICES = [
  { value: "", label: "All" },
  { value: "published", label: "Published" },
  { value: "hidden", label: "Hidden" },
];

const RATING_CHOICES = [
  { value: "", label: "Any rating" },
  { value: "5", label: "5 stars" },
  { value: "4", label: "4 stars" },
  { value: "3", label: "3 stars" },
  { value: "2", label: "2 stars" },
  { value: "1", label: "1 star" },
];

const FILTER_GRID =
  "mb-6 grid grid-cols-[minmax(0,1fr)] gap-3 rounded-card-sm bg-paper p-4 sm:grid-cols-[repeat(2,minmax(0,1fr))] xl:grid-cols-[repeat(3,minmax(0,1fr))_auto] xl:items-end";

// Constant element: react-perf (jsx-no-jsx-as-prop) flags JSX built inside the render.
const CLEAR_FILTERS = (
  <ButtonLink as={Link} href="/reviews" variant="ghost" size="sm">
    Clear filters
  </ButtonLink>
);

function propertyChoices(summary: ReviewSummary[]) {
  return [
    { value: "", label: "All properties" },
    ...summary.map((property) => ({ value: property.propertyId, label: property.name })),
  ];
}

function ReviewRow({ review, timeZone }: { review: StaffReview; timeZone: string }) {
  return (
    <TRow>
      <TCell label="Date" className="font-mono xl:w-[1%] xl:whitespace-nowrap">
        {formatInstant(review.submittedAt, timeZone)}
      </TCell>
      <TCell label="Property" className="font-medium xl:whitespace-nowrap">
        {review.property.name}
      </TCell>
      <TCell label="Guest" className="xl:whitespace-nowrap">
        <div className="flex flex-col gap-1">
          <span className="font-medium">{review.guestName}</span>
          <span className="font-sans text-caption text-slate">Shown as {review.displayName}</span>
        </div>
      </TCell>
      <TCell label="Overall" className="xl:w-[1%] xl:whitespace-nowrap">
        <OverallRating score={review.overall} />
      </TCell>
      <TCell label="Comment" className="xl:w-full">
        {review.comment ? (
          <p className="m-0 line-clamp-2 text-ink" title={review.comment}>
            {review.comment}
          </p>
        ) : (
          <span className="text-slate">—</span>
        )}
      </TCell>
      <TCell label="Status" className="xl:w-[1%] xl:whitespace-nowrap">
        <StatusPill domain="review.status" status={review.status} />
      </TCell>
      <TCell label="Actions" className="xl:w-[1%] xl:whitespace-nowrap">
        <div className="flex flex-wrap items-center gap-2">
          <HideReviewDialog
            reviewId={review.id}
            guestName={review.guestName}
            hidden={review.status !== "published"}
          />
          {review.status === "hidden" ? (
            <UnhideReviewButton reviewId={review.id} guestName={review.guestName} />
          ) : null}
        </div>
      </TCell>
    </TRow>
  );
}

export default async function ReviewsPage({
  searchParams,
}: {
  searchParams: Promise<Record<string, string | string[] | undefined>>;
}) {
  const context = await getOrgContext();
  if (!canSeeReviews(context.role)) {
    return (
      <>
        <PageHeader title="Reviews" />
        <ForbiddenState what="reviews" />
      </>
    );
  }

  const [org, raw] = await Promise.all([getOrg(), searchParams]);
  const filters = parseReviewFilters(raw);
  const [summary, page] = await Promise.all([reviewSummary(), listReviews(filters)]);
  const applied = reviewFilterQuery(filters);
  const nextHref = page.nextCursor ? nextReviewHref(filters, page.nextCursor) : null;
  const filtered = hasReviewFilters(filters);
  const choices = propertyChoices(summary);

  return (
    <>
      <PageHeader title="Reviews" />

      <PropertyTiles summary={summary} />

      <FilterForm query={applied} className={FILTER_GRID}>
        <Field>
          <FieldLabel>Property</FieldLabel>
          <Select name="propertyId" items={choices} defaultValue={filters.propertyId ?? ""}>
            <SelectTrigger>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {choices.map((choice) => (
                <SelectItem key={choice.value || "all"} value={choice.value}>
                  {choice.label}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </Field>
        <Field>
          <FieldLabel>Status</FieldLabel>
          <Select name="status" items={STATUS_CHOICES} defaultValue={filters.status ?? ""}>
            <SelectTrigger>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {STATUS_CHOICES.map((choice) => (
                <SelectItem key={choice.value || "all"} value={choice.value}>
                  {choice.label}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </Field>
        <Field>
          <FieldLabel>Rating</FieldLabel>
          <Select
            name="rating"
            items={RATING_CHOICES}
            defaultValue={filters.rating ? String(filters.rating) : ""}
          >
            <SelectTrigger>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {RATING_CHOICES.map((choice) => (
                <SelectItem key={choice.value || "any"} value={choice.value}>
                  {choice.label}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </Field>
        <div className="flex flex-wrap items-center gap-3">
          <Button type="submit" size="sm">
            Apply
          </Button>
          <Link
            href="/reviews"
            data-filter-clear
            className="inline-flex min-h-11 items-center px-2 font-sans text-body-sm font-medium text-ink underline underline-offset-4"
          >
            Clear
          </Link>
        </div>
      </FilterForm>

      {page.data.length === 0 ? (
        <EmptyState
          label={filtered ? "No reviews found" : "No reviews yet"}
          action={filtered ? CLEAR_FILTERS : null}
        >
          {filtered
            ? "No reviews match these filters. Try another property, status or rating."
            : "Reviews appear here after a guest sends one from a review link."}
        </EmptyState>
      ) : (
        <>
          <Table label="Reviews">
            <THead>
              <TRow>
                <TCell header className="xl:w-[1%] xl:whitespace-nowrap">
                  Date
                </TCell>
                <TCell header>Property</TCell>
                <TCell header>Guest</TCell>
                <TCell header className="xl:w-[1%] xl:whitespace-nowrap">
                  Overall
                </TCell>
                <TCell header className="xl:w-full">
                  Comment
                </TCell>
                <TCell header className="xl:w-[1%] xl:whitespace-nowrap">
                  Status
                </TCell>
                <TCell header className="xl:w-[1%] xl:whitespace-nowrap">
                  Actions
                </TCell>
              </TRow>
            </THead>
            <tbody>
              {page.data.map((review) => (
                <ReviewRow key={review.id} review={review} timeZone={org.timezone} />
              ))}
            </tbody>
          </Table>
          {nextHref ? (
            <div className="mt-6 flex justify-end">
              <ButtonLink as={Link} href={nextHref} variant="ghost" size="sm">
                Next page
              </ButtonLink>
            </div>
          ) : null}
        </>
      )}
    </>
  );
}
