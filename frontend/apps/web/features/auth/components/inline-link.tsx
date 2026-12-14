import Link from "next/link";

import { cn } from "@superhost/ui";

export function InlineLink({
  href,
  children,
  className,
}: {
  href: string;
  children: React.ReactNode;
  className?: string;
}) {
  return (
    <Link
      href={href}
      className={cn(
        "inline-flex min-h-11 items-center font-medium text-ink underline underline-offset-4",
        className,
      )}
    >
      {children}
    </Link>
  );
}
