import { cn } from "@superhost/ui";
import type { GuestBookingPayment } from "@superhost/validation";

import { statusView } from "../booking-status";

const STEPS = [
  { label: "Requested", detail: "You sent the request." },
  { label: "Confirmed", detail: "We accepted the stay." },
  { label: "Stay", detail: "Check in, then check out." },
] as const;

export function BookingTimeline({
  status,
  cancelledBy,
  cancelReason,
  paymentStatus,
}: {
  status: Parameters<typeof statusView>[0]["status"];
  cancelledBy: "guest" | "staff" | "system" | null;
  cancelReason: string;
  paymentStatus?: GuestBookingPayment["status"];
}) {
  const view = statusView({ status, cancelledBy, cancelReason, paymentStatus });

  return (
    <div className="flex flex-col gap-4">
      <ol className="m-0 flex list-none flex-col gap-3 p-0 sm:flex-row sm:gap-0">
        {STEPS.map((step, index) => {
          const done = view.step >= STEPS.length || index < view.step;
          const current = index === view.step;
          return (
            <li
              key={step.label}
              aria-current={current ? "step" : undefined}
              className="flex flex-1 items-start gap-3 sm:flex-col sm:gap-2"
            >
              <span
                aria-hidden="true"
                className={cn(
                  "grid size-9 shrink-0 place-items-center rounded-full border-[1.5px] font-mono text-caption uppercase",
                  done
                    ? "border-ink bg-ink text-paper"
                    : current
                      ? "border-ink bg-sand text-ink"
                      : "border-mortar bg-mist text-slate",
                )}
              >
                {index + 1}
              </span>
              <span className="flex flex-col gap-0.5">
                <span
                  className={cn(
                    "font-sans text-body-sm",
                    done || current ? "font-medium text-ink" : "text-slate",
                  )}
                >
                  {step.label}
                </span>
                <span className="font-sans text-body-sm text-slate">{step.detail}</span>
              </span>
            </li>
          );
        })}
      </ol>
      <p className="m-0 font-sans text-body-sm text-slate" aria-live="polite">
        {view.sentence}
      </p>
    </div>
  );
}
