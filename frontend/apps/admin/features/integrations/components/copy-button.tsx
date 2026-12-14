"use client";

import { useCallback, useState } from "react";

import { Button } from "@superhost/ui";

// Nothing secret goes through here: a stored key is never on the page to copy.
export function CopyButton({
  text,
  label = "Copy",
  disabled = false,
}: {
  text: string;
  label?: string;
  disabled?: boolean;
}) {
  const [copied, setCopied] = useState(false);
  const copy = useCallback(async () => {
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
    } catch {
      setCopied(false);
    }
  }, [text]);
  return (
    <span className="inline-flex items-center gap-2">
      <Button type="button" variant="ghost" size="sm" onClick={copy} disabled={disabled}>
        {copied ? "Copied" : label}
      </Button>
    </span>
  );
}
