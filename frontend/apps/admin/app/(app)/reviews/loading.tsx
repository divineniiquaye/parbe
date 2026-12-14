const TILES = [0, 1, 2, 3];
const ROWS = [0, 1, 2, 3, 4, 5];

export default function Loading() {
  return (
    <div role="status" aria-busy="true" className="flex flex-col gap-8">
      <span className="sr-only">Loading</span>
      <div className="flex flex-col gap-3">
        <div className="h-10 w-56 rounded-btn-sm bg-mist md:h-12" />
      </div>
      <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-4 3xl:grid-cols-6">
        {TILES.map((tile) => (
          <div key={tile} className="h-28 rounded-card-sm bg-paper" />
        ))}
      </div>
      <div className="h-[120px] rounded-card-sm bg-mist" />
      <div className="flex flex-col gap-3">
        {ROWS.map((row) => (
          <div key={row} className="h-[52px] rounded-card-sm bg-paper" />
        ))}
      </div>
    </div>
  );
}
