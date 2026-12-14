import { Card, MonoLabel } from "@superhost/ui";

export default function HomesLoading() {
  return (
    <div
      aria-busy="true"
      aria-live="polite"
      className="mx-auto w-full max-w-[calc(var(--container-page)+3rem)] px-4 py-10 md:px-6 md:py-16"
    >
      <MonoLabel>01 / Our apartments</MonoLabel>
      <div className="mt-3 flex flex-col gap-3">
        <div className="h-12 w-64 rounded-card-sm bg-sand" />
        <div className="h-5 w-full max-w-[38rem] rounded-btn-sm bg-mist" />
      </div>
      <Card className="mt-8">
        <p className="m-0 font-sans text-body-sm text-slate">Loading our apartments…</p>
      </Card>
      <div className="mt-6 grid gap-6 sm:grid-cols-2 lg:grid-cols-3">
        {[0, 1, 2].map((key) => (
          <Card key={key} className="flex flex-col gap-4">
            <div className="aspect-[4/3] rounded-card-sm bg-sand" />
            <div className="h-4 w-24 rounded-btn-sm bg-mist" />
            <div className="h-6 w-2/3 rounded-btn-sm bg-mist" />
            <div className="h-4 w-1/2 rounded-btn-sm bg-mist" />
          </Card>
        ))}
      </div>
    </div>
  );
}
