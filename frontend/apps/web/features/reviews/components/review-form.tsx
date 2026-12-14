"use client";

import Link from "next/link";
import { useActionState } from "react";

import {
  Button,
  ButtonLink,
  Field,
  FieldDescription,
  FieldError,
  FieldLabel,
  Input,
  RatingInput,
  Textarea,
} from "@superhost/ui";
import type { PropertyKind } from "@superhost/validation";

import { submitReviewAction } from "../actions";
import { REVIEW_CATEGORIES } from "../format";
import type { ReviewFormState } from "../types";

/*
 * The review form (design-tokens.md §8.7): overall and five category RatingInputs, an optional
 * comment (0..2000) and the display name, defaulted to the guest's first name. It posts to a
 * server action, which validates the same contract on the server and calls the Rust API; the
 * browser never talks to the API. A link used while the form was open swaps to the used sentence.
 */

function fieldError(state: ReviewFormState, key: string): string | undefined {
  return state?.status === "error" ? state.fields?.[key] : undefined;
}

function Notice({ children }: { children: React.ReactNode }) {
  return (
    <div className="flex flex-col items-start gap-5">
      <p className="m-0 max-w-[52ch] font-sans text-subheading-lg text-ink">{children}</p>
    </div>
  );
}

function successHref(kind: PropertyKind): string {
  return kind === "space" ? "/spaces" : "/homes";
}

function successLabel(kind: PropertyKind): string {
  return kind === "space" ? "See our spaces" : "See our apartments";
}

export function ReviewForm({
  token,
  guestFirstName,
  propertyKind,
}: {
  token: string;
  guestFirstName: string;
  propertyKind: PropertyKind;
}) {
  const [state, formAction, pending] = useActionState<ReviewFormState, FormData>(
    submitReviewAction,
    null,
  );

  if (state?.status === "published") {
    return (
      <Notice>
        Thank you. Your review is published.
        <span className="mt-4 flex">
          <ButtonLink as={Link} href={successHref(propertyKind)}>
            {successLabel(propertyKind)}
          </ButtonLink>
        </span>
      </Notice>
    );
  }

  if (state?.status === "used") {
    return <Notice>Thank you. We already have your review for this stay.</Notice>;
  }

  if (state?.status === "expired") {
    return (
      <Notice>
        This review link has expired. If you would still like to tell us about your stay, use the{" "}
        <Link
          href="/contact"
          className="font-medium text-clay underline underline-offset-4 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-clay"
        >
          contact page
        </Link>
        .
      </Notice>
    );
  }

  const overallError = fieldError(state, "overall");
  const commentError = fieldError(state, "comment");
  const displayNameError = fieldError(state, "displayName");
  const generalError =
    state?.status === "error" && state.fields === undefined ? state.message : null;

  return (
    <form action={formAction} className="flex flex-col gap-6">
      <input type="hidden" name="token" value={token} />

      <Field invalid={Boolean(overallError)}>
        <RatingInput label="Overall" name="overall" required />
        {overallError ? <FieldError match>{overallError}</FieldError> : null}
      </Field>

      <fieldset className="m-0 flex flex-col gap-4 border-0 p-0">
        <legend className="mb-1 font-sans text-body-sm font-medium text-ink">
          The details of your stay
        </legend>
        <div className="grid gap-4 sm:grid-cols-2">
          {REVIEW_CATEGORIES.map((category) => {
            const error = fieldError(state, `ratings.${category.key}`);
            return (
              <Field key={category.key} invalid={Boolean(error)}>
                <RatingInput label={category.label} name={`ratings.${category.key}`} required />
                {error ? <FieldError match>{error}</FieldError> : null}
              </Field>
            );
          })}
        </div>
      </fieldset>

      <Field invalid={Boolean(commentError)}>
        <FieldLabel>Comment</FieldLabel>
        <Textarea name="comment" maxLength={2000} />
        <FieldDescription>What should other guests know?</FieldDescription>
        {commentError ? <FieldError match>{commentError}</FieldError> : null}
      </Field>

      <Field invalid={Boolean(displayNameError)}>
        <FieldLabel>Name to show</FieldLabel>
        <Input
          name="displayName"
          defaultValue={guestFirstName}
          autoComplete="given-name"
          maxLength={40}
          required
        />
        <FieldDescription>Shown with your review, with the month of your stay.</FieldDescription>
        {displayNameError ? <FieldError match>{displayNameError}</FieldError> : null}
      </Field>

      {generalError ? (
        <p role="alert" className="m-0 font-sans text-body-sm text-danger">
          {generalError}
        </p>
      ) : null}

      <div>
        <Button type="submit" loading={pending}>
          Send review
        </Button>
      </div>
    </form>
  );
}
