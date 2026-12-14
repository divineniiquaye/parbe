import { Field as BaseField } from "@base-ui/react/field";
import type { ComponentProps } from "react";

import { cn } from "./cn";

export function Field({ className, ...rest }: ComponentProps<typeof BaseField.Root>) {
  // min-w-0: a field is often a grid child, and its control's unbroken label must not widen the column.
  return (
    <BaseField.Root className={cn("flex w-full min-w-0 flex-col gap-2", className)} {...rest} />
  );
}

export function FieldLabel({ className, ...rest }: ComponentProps<typeof BaseField.Label>) {
  return (
    <BaseField.Label
      className={cn("font-sans text-body-sm font-medium text-ink", className)}
      {...rest}
    />
  );
}

export function FieldDescription({
  className,
  ...rest
}: ComponentProps<typeof BaseField.Description>) {
  return (
    <BaseField.Description
      className={cn("font-sans text-body-sm text-slate", className)}
      {...rest}
    />
  );
}

export function FieldError({ className, ...rest }: ComponentProps<typeof BaseField.Error>) {
  return (
    <BaseField.Error className={cn("font-sans text-body-sm text-danger", className)} {...rest} />
  );
}
