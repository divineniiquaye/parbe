"use client";

import { useCallback, useEffect, useState } from "react";

export function useCountdown(initialSeconds = 0) {
  const [seconds, setSeconds] = useState(initialSeconds);

  useEffect(() => {
    if (seconds <= 0) return;
    const timer = setTimeout(() => setSeconds((current) => (current > 0 ? current - 1 : 0)), 1000);
    return () => clearTimeout(timer);
  }, [seconds]);

  const start = useCallback((next: number) => setSeconds(Math.max(0, Math.ceil(next))), []);
  return { seconds, start, running: seconds > 0 };
}
