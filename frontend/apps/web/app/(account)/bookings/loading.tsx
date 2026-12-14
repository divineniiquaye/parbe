import { Card, MonoLabel } from "@superhost/ui";

export default function BookingsLoading() {
  return (
    <div
      aria-busy="true"
      aria-live="polite"
      className="mx-auto flex w-full max-w-[calc(var(--container-page)+3rem)] flex-col gap-4 px-4 py-10 md:px-6 md:py-16"
    >
      <MonoLabel>03 / My bookings</MonoLabel>
      <p className="m-0 font-sans text-body-sm text-slate">Loading your bookings…</p>
      <div className="flex flex-col gap-4">
        {[0, 1].map((key) => (
          <Card key={key} className="flex gap-4 p-4 sm:p-5">
            <div className="h-24 w-24 shrink-0 rounded-card-sm bg-sand sm:h-28 sm:w-36" />
            <div className="flex flex-1 flex-col gap-2">
              <div className="h-3 w-20 rounded-btn-sm bg-mist" />
              <div className="h-5 w-2/3 rounded-btn-sm bg-mist" />
              <div className="h-4 w-1/2 rounded-btn-sm bg-mist" />
              <div className="h-3 w-24 rounded-btn-sm bg-mist" />
            </div>
          </Card>
        ))}
      </div>
    </div>
  );
}
