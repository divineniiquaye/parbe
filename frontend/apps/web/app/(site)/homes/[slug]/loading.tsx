import { Card, MonoLabel } from "@superhost/ui";

export default function PropertyLoading() {
  return (
    <div
      aria-busy="true"
      aria-live="polite"
      className="mx-auto w-full max-w-[calc(var(--container-page)+3rem)] px-4 pt-6 pb-28 md:px-6 md:pt-10 lg:pb-16"
    >
      <MonoLabel>01 / Our apartments</MonoLabel>
      <div className="mt-3 flex flex-col gap-8">
        <div className="aspect-[4/3] w-full rounded-card bg-sand" />
        <div className="lg:grid lg:grid-cols-[minmax(0,1fr)_380px] lg:gap-10">
          <div className="flex flex-col gap-4">
            <p className="m-0 font-sans text-body-sm text-slate">Loading this property…</p>
            <div className="h-4 w-32 rounded-btn-sm bg-mist" />
            <div className="h-14 w-3/4 rounded-card-sm bg-sand" />
            <div className="h-4 w-1/2 rounded-btn-sm bg-mist" />
          </div>
          <Card className="mt-6 flex flex-col gap-4 lg:mt-0">
            <div className="h-6 w-32 rounded-btn-sm bg-mist" />
            <div className="h-11 w-full rounded-btn-sm bg-mist" />
            <div className="h-11 w-full rounded-btn-sm bg-mist" />
            <div className="h-11 w-full rounded-btn bg-sand" />
          </Card>
        </div>
      </div>
    </div>
  );
}
