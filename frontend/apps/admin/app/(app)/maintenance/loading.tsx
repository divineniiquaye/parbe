const ROWS = [0, 1, 2, 3, 4];

export default function Loading() {
  return (
    <div role="status" aria-busy="true" className="flex flex-col gap-6">
      <span className="sr-only">Loading</span>
      <div className="h-10 w-64 rounded-btn-sm bg-mist md:h-12" />
      <div className="h-11 w-full max-w-72 rounded-pill bg-mist" />
      <div className="grid gap-3 rounded-card-sm bg-paper p-4 sm:grid-cols-2 xl:grid-cols-4">
        <div className="h-11 rounded-btn-sm bg-mist" />
        <div className="h-11 rounded-btn-sm bg-mist" />
      </div>
      <div className="flex flex-col gap-3">
        {ROWS.map((row) => (
          <div key={row} className="h-[52px] rounded-card-sm bg-paper" />
        ))}
      </div>
    </div>
  );
}
