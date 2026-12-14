import { useCallback } from "react";

export function useSelectChange(onChange: (value: string) => void) {
  return useCallback(
    (value: unknown) => {
      if (typeof value === "string") onChange(value);
    },
    [onChange],
  );
}
