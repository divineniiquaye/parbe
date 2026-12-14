import { Card, MonoLabel } from "@superhost/ui";

export default function BookingLoading() {
  return (
    <div
      aria-busy="true"
      aria-live="polite"
      className="mx-auto w-full max-w-[calc(var(--container-page)+3rem)] px-4 py-10 md:px-6 md:py-16"
    >
      <MonoLabel>Booking</MonoLabel>
      <p className="m-0 mt-3 font-sans text-body-sm text-slate">Loading your booking…</p>
      <div className="mt-6 grid gap-6 lg:grid-cols-[minmax(0,1fr)_360px]">
        <div className="flex flex-col gap-6">
          <Card className="flex flex-col gap-4">
            <div className="h-5 w-32 rounded-btn-sm bg-mist" />
            <div className="h-16 w-full rounded-btn-sm bg-mist" />
          </Card>
          <Card className="flex flex-col gap-4">
            <div className="h-5 w-24 rounded-btn-sm bg-mist" />
            <div className="grid gap-4 sm:grid-cols-2">
              {[0, 1, 2, 3].map((key) => (
                <div key={key} className="h-10 w-full rounded-btn-sm bg-mist" />
              ))}
            </div>
          </Card>
        </div>
        <Card className="flex flex-col gap-4">
          <div className="h-5 w-24 rounded-btn-sm bg-mist" />
          <div className="h-8 w-32 rounded-btn-sm bg-mist" />
        </Card>
      </div>
    </div>
  );
}
