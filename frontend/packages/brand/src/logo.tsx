import type { CSSProperties, HTMLAttributes } from "react";

import { Mark } from "./mark";

export type LogoVariant = "lockup" | "wordmark" | "mark";
export type LogoTone = "dark" | "light";

export interface LogoProps extends Omit<HTMLAttributes<HTMLSpanElement>, "children"> {
  variant?: LogoVariant;
  tone?: LogoTone;
  /** Optional small mono text after the wordmark in the lockup, such as a product line. */
  descriptor?: string;
}

const LABEL = "Parbe";

// Style objects that do not depend on props are module constants. react-perf
// (jsx-no-new-object-as-prop) flags object literals created in the render scope.
const MARK_BOX: CSSProperties = { height: "1.4em", width: "1.4em", display: "block" };
const MARK_BOX_LOCKUP: CSSProperties = { ...MARK_BOX, flexShrink: 0 };

const WORDMARK: CSSProperties = {
  fontFamily: "var(--font-display)",
  textTransform: "uppercase",
  letterSpacing: "-0.01em",
  lineHeight: 0.9,
  fontSize: "1.25em",
};
const WORDMARK_DARK: CSSProperties = { ...WORDMARK, color: "var(--color-ink)" };
const WORDMARK_LIGHT: CSSProperties = { ...WORDMARK, color: "var(--color-sandy)" };

// 0.6em of the 20px lockup size is the 12px descriptor the spec asks for.
const DESCRIPTOR_BOX: CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  gap: "0.6em",
  marginLeft: "0.4em",
  paddingLeft: "0.6em",
  borderLeft: "1px solid var(--color-mortar)",
  fontFamily: "var(--font-mono)",
  fontSize: "0.6em",
  letterSpacing: "-0.03em",
  textTransform: "uppercase",
  lineHeight: 1.6,
};
const DESCRIPTOR_DARK: CSSProperties = { ...DESCRIPTOR_BOX, color: "var(--color-slate)" };
const DESCRIPTOR_LIGHT: CSSProperties = { ...DESCRIPTOR_BOX, color: "var(--color-mortar)" };

function rootStyle(ink: string, overrides?: CSSProperties): CSSProperties {
  return {
    display: "inline-flex",
    alignItems: "center",
    gap: "0.35em",
    color: ink,
    lineHeight: 1,
    textDecoration: "none",
    ...overrides,
  };
}

export function Logo({ variant = "lockup", tone = "dark", descriptor, style, ...rest }: LogoProps) {
  const light = tone === "light";
  const ink = light ? "var(--color-paper)" : "var(--color-ink)";
  const markVariant = light ? "inverse" : "solid";
  const wordmarkStyle = light ? WORDMARK_LIGHT : WORDMARK_DARK;

  if (variant === "mark") {
    return (
      <span role="img" aria-label={LABEL} style={rootStyle(ink, { ...style, gap: 0 })} {...rest}>
        <Mark variant={markVariant} decorative style={MARK_BOX} />
      </span>
    );
  }

  const wordmark = (
    <span aria-hidden="true" style={wordmarkStyle}>
      PARBE
    </span>
  );

  if (variant === "wordmark") {
    return (
      <span role="img" aria-label={LABEL} style={rootStyle(ink, style)} {...rest}>
        {wordmark}
      </span>
    );
  }

  return (
    <span role="img" aria-label={LABEL} style={rootStyle(ink, style)} {...rest}>
      <Mark variant={markVariant} decorative style={MARK_BOX_LOCKUP} />
      {wordmark}
      {descriptor ? (
        <span aria-hidden="true" style={light ? DESCRIPTOR_LIGHT : DESCRIPTOR_DARK}>
          {descriptor}
        </span>
      ) : null}
    </span>
  );
}
