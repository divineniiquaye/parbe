import Link from "next/link";
import type { ReactNode } from "react";

export function InlineLink({
  href,
  children,
  className,
}: {
  href: string;
  children: ReactNode;
  className?: string;
}) {
  return (
    <Link
      href={href}
      className={`inline-flex min-h-11 items-center font-medium text-ink underline underline-offset-4 ${className ?? ""}`.trim()}
    >
      {children}
    </Link>
  );
}
