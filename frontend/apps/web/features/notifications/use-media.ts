"use client";

import { useSyncExternalStore } from "react";

/*
 * Reads a media query in the browser. The server render and the first hydration pass see `false`, so
 * the layout that depends on the query is chosen after mount and the markup never disagrees.
 */
export function useMediaQuery(query: string): boolean {
  return useSyncExternalStore(
    (notify) => {
      const media = window.matchMedia(query);
      media.addEventListener("change", notify);
      return () => media.removeEventListener("change", notify);
    },
    () => window.matchMedia(query).matches,
    () => false,
  );
}

export function useIsWide(): boolean {
  return useMediaQuery("(min-width: 768px)");
}
