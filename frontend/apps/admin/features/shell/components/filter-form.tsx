"use client";

import { type MouseEvent, type ReactNode, useCallback, useState } from "react";

import { filterFormKey } from "../filter-form-key";

export function FilterForm({
  query,
  className,
  children,
}: {
  query: string;
  className: string;
  children: ReactNode;
}) {
  const [clears, setClears] = useState(0);
  const onClickCapture = useCallback((event: MouseEvent<HTMLFormElement>) => {
    if (event.target instanceof Element && event.target.closest("[data-filter-clear]")) {
      setClears((count) => count + 1);
    }
  }, []);
  return (
    <form
      key={filterFormKey(query, clears)}
      method="get"
      className={className}
      onClickCapture={onClickCapture}
    >
      {children}
    </form>
  );
}
