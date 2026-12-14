import { Accordion as BaseAccordion } from "@base-ui/react/accordion";
import { ChevronDown } from "lucide-react";
import type { ComponentProps } from "react";

import { cn } from "./cn";

export const Accordion = BaseAccordion.Root;

export function AccordionItem({ className, ...rest }: ComponentProps<typeof BaseAccordion.Item>) {
  return (
    <BaseAccordion.Item
      className={cn("border-b border-mortar last:border-b-0", className)}
      {...rest}
    />
  );
}

export function AccordionHeader({
  className,
  ...rest
}: ComponentProps<typeof BaseAccordion.Header>) {
  return <BaseAccordion.Header className={cn("m-0", className)} {...rest} />;
}

export function AccordionTrigger({
  className,
  children,
  ...rest
}: ComponentProps<typeof BaseAccordion.Trigger>) {
  return (
    <BaseAccordion.Trigger
      className={cn(
        "group flex min-h-11 w-full cursor-pointer items-center justify-between gap-4 py-4 text-left font-sans text-body font-medium text-ink",
        className,
      )}
      {...rest}
    >
      {children}
      <ChevronDown
        aria-hidden="true"
        size={20}
        strokeWidth={1.5}
        className="shrink-0 transition-transform duration-fast ease-out-quart group-data-panel-open:rotate-180 motion-reduce:transition-none"
      />
    </BaseAccordion.Trigger>
  );
}

export function AccordionPanel({ className, ...rest }: ComponentProps<typeof BaseAccordion.Panel>) {
  return (
    <BaseAccordion.Panel
      className={cn(
        "overflow-hidden font-sans text-body-sm text-slate data-ending-style:opacity-0 data-starting-style:opacity-0 transition-opacity duration-fast motion-reduce:transition-none",
        className,
      )}
      {...rest}
    />
  );
}
