"use client";

import { useCallback, useState, useTransition } from "react";

import { Button, toastManager } from "@superhost/ui";

import { unhideReviewAction } from "../actions";

export function UnhideReviewButton({
  reviewId,
  guestName,
}: {
  reviewId: string;
  guestName: string;
}) {
  const [error, setError] = useState<string | null>(null);
  const [pending, startTransition] = useTransition();

  const unhide = useCallback(() => {
    setError(null);
    startTransition(async () => {
      const result = await unhideReviewAction(reviewId);
      if (result.ok) {
        toastManager.add({ title: "Review published again", type: "success" });
      } else {
        setError(result.error);
      }
    });
  }, [reviewId]);

  return (
    <div className="flex flex-col items-start gap-1">
      <Button
        variant="ghost"
        size="sm"
        loading={pending}
        onClick={unhide}
        aria-label={`Unhide the review by ${guestName}`}
      >
        Unhide
      </Button>
      <p aria-live="polite" className="m-0 min-h-0 font-sans text-caption text-danger">
        {error}
      </p>
    </div>
  );
}
