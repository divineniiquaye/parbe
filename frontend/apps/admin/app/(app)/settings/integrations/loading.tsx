export default function Loading() {
  return (
    <div role="status" aria-busy="true" className="flex flex-col gap-8">
      <span className="sr-only">Loading integrations</span>
      <div className="flex flex-col gap-3">
        <div className="h-3 w-40 rounded-btn-sm bg-mist" />
        <div className="h-10 w-3/4 max-w-md rounded-btn-sm bg-mist md:h-12" />
      </div>
      <div className="h-11 w-full max-w-md rounded-pill bg-mist" />
      <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
        <div className="h-32 rounded-card-sm bg-paper" />
        <div className="h-32 rounded-card-sm bg-paper" />
        <div className="h-32 rounded-card-sm bg-paper" />
        <div className="h-32 rounded-card-sm bg-paper" />
      </div>
      <div className="h-64 rounded-card-sm bg-paper" />
    </div>
  );
}
