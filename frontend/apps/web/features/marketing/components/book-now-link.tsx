"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";

import { ButtonLink } from "@superhost/ui";

const PROPERTY = /^\/homes\/[^/]+$/;

export function BookNowLink() {
  const pathname = usePathname();
  const onProperty = pathname !== null && PROPERTY.test(pathname);
  return (
    <ButtonLink as={Link} prefetch={false} href={onProperty ? "#book" : "/homes"} size="sm">
      Book now
    </ButtonLink>
  );
}
