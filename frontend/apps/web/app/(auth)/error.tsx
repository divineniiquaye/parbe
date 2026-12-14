"use client";

import { Card, MonoLabel } from "@superhost/ui";

import { InlineLink } from "../../features/auth";

export default function AuthError() {
  return (
    <>
      <MonoLabel>Account</MonoLabel>
      <Card className="mt-4 flex flex-col gap-4" tone="mist">
        <h1 className="m-0 font-sans text-subheading font-medium text-ink">
          This page did not load
        </h1>
        <p className="m-0 font-sans text-body-sm text-slate">
          Sign-in is having a moment. Try again, or come back in a few minutes.
        </p>
        <InlineLink href="/">Back to Ebaar Homes</InlineLink>
      </Card>
    </>
  );
}
