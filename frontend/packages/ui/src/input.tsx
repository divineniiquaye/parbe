import { Field as BaseField } from "@base-ui/react/field";
import { Input as BaseInput } from "@base-ui/react/input";
import type { ComponentProps } from "react";

import { cn } from "./cn";

const CONTROL =
  "w-full min-w-0 rounded-btn-sm border-[1.5px] border-taupe bg-mist font-sans text-body text-ink placeholder:text-slate data-invalid:border-danger disabled:cursor-not-allowed disabled:opacity-50 motion-reduce:transition-none";

export function Input({ className, ...rest }: ComponentProps<typeof BaseInput>) {
  return <BaseInput className={cn(CONTROL, "h-11 px-3", className)} {...rest} />;
}

// A constant element: Base UI clones it for the render prop, so it is not rebuilt per render.
const TEXTAREA = <textarea />;

export function Textarea({ className, ...rest }: ComponentProps<typeof BaseField.Control>) {
  return (
    <BaseField.Control
      render={TEXTAREA}
      className={cn(CONTROL, "min-h-28 px-3 py-2.5 leading-[1.4]", className)}
      {...rest}
    />
  );
}
