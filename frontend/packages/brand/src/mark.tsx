import type { CSSProperties, SVGProps } from "react";

export type MarkVariant = "solid" | "inverse" | "mono";

export interface MarkProps extends Omit<SVGProps<SVGSVGElement>, "children"> {
  variant?: MarkVariant;
  label?: string;
  decorative?: boolean;
}

// A rounded square cut by a horizontal seam: a stacked, layered mark with no product metaphor.
export const MARK_BODY_PATH =
  "M7 3 H17 A4 4 0 0 1 21 7 V17 A4 4 0 0 1 17 21 H7 A4 4 0 0 1 3 17 V7 A4 4 0 0 1 7 3 Z";
export const MARK_SEAM_PATH = "M7 10.5 H17 V13.5 H7 Z";
const BODY = MARK_BODY_PATH;
const SEAM = MARK_SEAM_PATH;

// Fills are module constants: react-perf (jsx-no-new-object-as-prop) flags literals made per render.
const BODY_FILL_SOLID: CSSProperties = { fill: "var(--color-terracotta)" };
const BODY_FILL_INVERSE: CSSProperties = { fill: "var(--color-sandy)" };
const SEAM_FILL: CSSProperties = { fill: "var(--color-ink)" };

export function Mark({
  variant = "solid",
  label = "Parbe",
  decorative = false,
  style,
  ...rest
}: MarkProps) {
  const a11y = decorative
    ? { "aria-hidden": true as const, focusable: false }
    : { role: "img" as const, "aria-label": label, focusable: false };

  if (variant === "mono") {
    return (
      <svg viewBox="0 0 24 24" style={style} {...a11y} {...rest}>
        <path d={`${BODY} ${SEAM}`} fill="currentColor" fillRule="evenodd" />
      </svg>
    );
  }

  const bodyFill = variant === "inverse" ? BODY_FILL_INVERSE : BODY_FILL_SOLID;

  return (
    <svg viewBox="0 0 24 24" style={style} {...a11y} {...rest}>
      <path d={BODY} style={bodyFill} />
      <path d={SEAM} style={SEAM_FILL} />
    </svg>
  );
}
