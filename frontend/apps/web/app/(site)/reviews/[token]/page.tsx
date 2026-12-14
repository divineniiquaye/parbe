import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";

import { Card, MonoLabel } from "@superhost/ui";
import type { ReviewLookup } from "@superhost/validation";

import { PropertyPhoto } from "../../../../features/homes";
import { lookupReview, ReviewForm } from "../../../../features/reviews";
import { ApiError } from "../../../../lib/api";
import { stayRangeLabel } from "../../../../lib/format";

/*
 * The emailed review link (design-tokens.md §8.7, api.md §25.2, AGENTS.md §7 carve-out). This is the
 * one page where a token may appear in the URL: it sends `Referrer-Policy: no-referrer` from
 * `proxy.ts`, is `noindex`, has no canonical, and hands the token to the API only in a POST body.
 * Unknown or malformed tokens render the site 404; used, reviewed and expired links never show the
 * form.
 */

export const dynamic = "force-dynamic";

export const metadata: Metadata = {
  title: "Your review — Ebaar Homes",
  robots: { index: false, follow: false },
};

async function loadReview(token: string): Promise<ReviewLookup> {
  try {
    return await lookupReview(token);
  } catch (error) {
    if (error instanceof ApiError && (error.status === 404 || error.status === 400)) notFound();
    throw error;
  }
}

function ContactLink() {
  return (
    <Link
      href="/contact"
      className="font-medium text-clay underline underline-offset-4 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-clay"
    >
      contact page
    </Link>
  );
}

export default async function ReviewPage({ params }: { params: Promise<{ token: string }> }) {
  const { token } = await params;
  const review = await loadReview(token);

  return (
    <div className="mx-auto w-full max-w-[calc(640px+2rem)] px-4 py-10 md:py-16">
      <Card className="flex flex-col gap-6">
        {review.status === "open" ? (
          <>
            <div className="flex flex-col gap-2">
              <MonoLabel>YOUR STAY</MonoLabel>
              <h1 className="m-0 font-sans text-[24px] leading-[1.2] font-book uppercase text-ink">
                How was {review.property.title}?
              </h1>
              <p className="m-0 font-mono text-caption uppercase text-slate">
                {stayRangeLabel(review.stay.checkIn, review.stay.checkOut)}
              </p>
            </div>
            <PropertyPhoto
              photo={review.property.coverPhoto}
              title={review.property.title}
              sizes="(min-width: 640px) 640px, 100vw"
              priority
              className="aspect-video rounded-card-sm"
            />
            <ReviewForm
              token={token}
              guestFirstName={review.guestFirstName}
              propertyKind={review.property.kind}
            />
          </>
        ) : review.status === "expired" ? (
          <p className="m-0 max-w-[52ch] font-sans text-subheading-lg text-ink">
            This review link has expired. If you would still like to tell us about your stay, use
            the <ContactLink />.
          </p>
        ) : (
          <p className="m-0 max-w-[52ch] font-sans text-subheading-lg text-ink">
            Thank you. We already have your review for this stay.
          </p>
        )}
      </Card>
    </div>
  );
}
