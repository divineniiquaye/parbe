"use client";

import { useEffect } from "react";

import { subscribeVisualViewport } from "./visual-viewport";

export function useVisualViewport(target: HTMLElement | null, enabled: boolean): void {
  useEffect(() => {
    if (!enabled || !target || typeof window === "undefined") return;
    return subscribeVisualViewport(window.visualViewport, target);
  }, [target, enabled]);
}
