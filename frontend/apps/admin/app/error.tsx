"use client";

import { ErrorPanel } from "@/features/shell";

export default function RootError({
  error,
  reset,
}: {
  error: Error & { digest?: string };
  reset: () => void;
}) {
  return (
    <main id="main" className="mx-auto flex min-h-dvh w-full max-w-[720px] items-center p-4 md:p-8">
      <ErrorPanel error={error} reset={reset} />
    </main>
  );
}
