import { createElement, type ReactNode } from "react";

export function JsonLd({ json }: { json: string }): ReactNode {
  return createElement("script", {
    type: "application/ld+json",
    dangerouslySetInnerHTML: { __html: json.replace(/</g, "\\u003c") },
  });
}
