"use client";

import { useEffect } from "react";

import { subscribeVisualViewport } from "./visual-viewport";

export function useVisualViewport(target: HTMLElement | null, enabled: boolean): void {
  useEffect(() => {
    if (!enabled || !target || typeof window === "undefined") return;
    const dispose = subscribeVisualViewport(window.visualViewport, target);
    return () => {
      dispose();
      target.style.top = "";
      target.style.height = "";
    };
  }, [target, enabled]);
}
