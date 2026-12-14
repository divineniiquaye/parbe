"use client";

import { usePathname } from "next/navigation";
import { useEffect, useRef } from "react";

import { sendVisitBeacon } from "../beacon";

export function VisitBeacon() {
  const pathname = usePathname();
  const lastPath = useRef<string | null>(null);

  useEffect(() => {
    if (lastPath.current === pathname) return;
    lastPath.current = pathname;
    sendVisitBeacon({ pathname, referrer: document.referrer, navigator });
  }, [pathname]);

  return null;
}
