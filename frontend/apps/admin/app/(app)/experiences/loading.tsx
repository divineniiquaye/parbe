const ROWS = [0, 1, 2, 3, 4, 5];

export default function Loading() {
  return (
    <div role="status" aria-busy="true" className="flex flex-col gap-8">
      <span className="sr-only">Loading</span>
      <div className="flex flex-col gap-3">
        <div className="h-10 w-64 rounded-btn-sm bg-mist md:h-12" />
        <div className="h-3 w-40 rounded-btn-sm bg-mist" />
      </div>
      <div className="h-[52px] rounded-card-sm bg-mist" />
      <div className="flex flex-col gap-3">
        {ROWS.map((row) => (
          <div key={row} className="h-[52px] rounded-card-sm bg-paper" />
        ))}
      </div>
    </div>
  );
}
