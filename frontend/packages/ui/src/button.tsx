import type { ButtonHTMLAttributes, ComponentPropsWithRef, ElementType, Ref } from "react";

import { cn } from "./cn";

export type ButtonVariant = "primary" | "dark" | "ghost" | "link" | "inverse" | "danger";
export type ButtonSize = "sm" | "md";

const BASE =
  "inline-flex min-h-11 cursor-pointer select-none items-center justify-center gap-2 font-sans text-body font-medium leading-[1.25] no-underline transition-[background-color,border-color,color,opacity,transform] duration-fast ease-out-quart active:scale-[0.98] motion-reduce:transition-none motion-reduce:active:scale-100 disabled:cursor-not-allowed disabled:opacity-50";

// design-tokens.md §5: primary is the terracotta brand action; dark is the ink variant for dense UI.
const VARIANT: Record<ButtonVariant, string> = {
  primary: "rounded-btn bg-terracotta text-ink hover:bg-clay hover:text-paper",
  dark: "rounded-btn bg-ink text-paper hover:bg-umber",
  ghost: "rounded-btn-sm border-[1.5px] border-ink bg-transparent text-ink hover:bg-mist",
  link: "rounded-btn-sm bg-transparent px-1 text-clay underline-offset-4 hover:underline",
  inverse: "rounded-btn bg-sandy text-ink hover:bg-sand",
  danger: "rounded-btn border-[1.5px] border-danger bg-paper text-danger hover:bg-mist",
};

const SIZE: Record<ButtonSize, string> = {
  md: "px-6 py-4",
  sm: "px-4 py-2.5",
};

export function buttonClass({
  variant = "primary",
  size = "md",
  className,
}: { variant?: ButtonVariant; size?: ButtonSize; className?: string } = {}): string {
  const sizing = variant === "link" ? "" : SIZE[size];
  return cn(BASE, VARIANT[variant], sizing, className);
}

export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant;
  size?: ButtonSize;
  loading?: boolean;
  ref?: Ref<HTMLButtonElement>;
}

function Spinner() {
  return (
    <svg
      aria-hidden="true"
      viewBox="0 0 24 24"
      width="1.1em"
      height="1.1em"
      className="animate-spin motion-reduce:animate-none"
    >
      <circle
        cx="12"
        cy="12"
        r="9"
        fill="none"
        stroke="currentColor"
        strokeWidth="2.5"
        opacity="0.25"
      />
      <path
        d="M21 12a9 9 0 0 0-9-9"
        fill="none"
        stroke="currentColor"
        strokeWidth="2.5"
        strokeLinecap="round"
      />
    </svg>
  );
}

export function Button({
  variant = "primary",
  size = "md",
  loading = false,
  disabled,
  type = "button",
  className,
  children,
  ref,
  ...rest
}: ButtonProps) {
  return (
    <button
      ref={ref}
      type={type}
      className={buttonClass({ variant, size, className })}
      disabled={disabled || loading}
      aria-busy={loading || undefined}
      {...rest}
    >
      {loading ? <Spinner /> : null}
      {children}
    </button>
  );
}

export type ButtonLinkProps<T extends ElementType = "a"> = {
  as?: T;
  variant?: ButtonVariant;
  size?: ButtonSize;
  className?: string;
} & Omit<ComponentPropsWithRef<T>, "as" | "className" | "variant" | "size">;

export function ButtonLink<T extends ElementType = "a">({
  as,
  variant = "primary",
  size = "md",
  className,
  ...rest
}: ButtonLinkProps<T>) {
  const Comp: ElementType = as ?? "a";
  return <Comp className={buttonClass({ variant, size, className })} {...rest} />;
}
