import type { CSSProperties, SVGProps } from "react";

export type MarkVariant = "solid" | "inverse" | "mono";

export interface MarkProps extends Omit<SVGProps<SVGSVGElement>, "children"> {
  variant?: MarkVariant;
  label?: string;
  decorative?: boolean;
}

export const MARK_BODY_PATH = "M3 9 A9 9 0 0 1 21 9 V21 H3 Z";
export const MARK_DOOR_PATH = "M9.5 21 V13 A2.5 2.5 0 0 1 14.5 13 V21 Z";
const BODY = MARK_BODY_PATH;
const DOOR = MARK_DOOR_PATH;

// Fills are module constants: react-perf (jsx-no-new-object-as-prop) flags literals made per render.
const BODY_FILL_SOLID: CSSProperties = { fill: "var(--color-terracotta)" };
const BODY_FILL_INVERSE: CSSProperties = { fill: "var(--color-sandy)" };
const DOOR_FILL: CSSProperties = { fill: "var(--color-ink)" };

export function Mark({
  variant = "solid",
  label = "Ebaar Homes",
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
        <path d={`${BODY} ${DOOR}`} fill="currentColor" fillRule="evenodd" />
      </svg>
    );
  }

  const bodyFill = variant === "inverse" ? BODY_FILL_INVERSE : BODY_FILL_SOLID;

  return (
    <svg viewBox="0 0 24 24" style={style} {...a11y} {...rest}>
      <path d={BODY} style={bodyFill} />
      <path d={DOOR} style={DOOR_FILL} />
    </svg>
  );
}
