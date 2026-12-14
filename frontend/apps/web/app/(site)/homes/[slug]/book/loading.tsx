import { Card, MonoLabel } from "@superhost/ui";

export default function BookLoading() {
  return (
    <div
      aria-busy="true"
      aria-live="polite"
      className="mx-auto w-full max-w-[calc(var(--container-page)+3rem)] px-4 py-10 md:px-6 md:py-16"
    >
      <div className="mx-auto flex w-full max-w-[720px] flex-col gap-6">
        <MonoLabel>02 / Request to book</MonoLabel>
        <p className="m-0 font-sans text-body-sm text-slate">Loading your stay…</p>
        <Card className="flex flex-col gap-4">
          <div className="h-24 w-full rounded-card-sm bg-mist" />
          <div className="h-6 w-2/3 rounded-btn-sm bg-mist" />
          <div className="h-4 w-1/2 rounded-btn-sm bg-mist" />
        </Card>
        <Card className="flex flex-col gap-4">
          <div className="h-11 w-full rounded-btn-sm bg-mist" />
          <div className="h-11 w-full rounded-btn-sm bg-mist" />
          <div className="h-28 w-full rounded-btn-sm bg-mist" />
        </Card>
      </div>
    </div>
  );
}
