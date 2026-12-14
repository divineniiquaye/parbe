const TILES = [0, 1, 2];
const ROWS = [0, 1, 2, 3, 4];

export default function Loading() {
  return (
    <div role="status" aria-busy="true" className="flex flex-col gap-6">
      <span className="sr-only">Loading</span>
      <div className="flex flex-col gap-3">
        <div className="h-10 w-56 rounded-btn-sm bg-mist md:h-12" />
      </div>
      <div className="h-5 w-full max-w-xl rounded-btn-sm bg-mist" />
      <div className="h-11 w-full max-w-72 rounded-pill bg-mist" />
      <div className="grid grid-cols-2 gap-4 md:grid-cols-3 xl:grid-cols-6">
        {TILES.map((tile) => (
          <div key={tile} className="h-[116px] min-w-0 rounded-card-sm bg-paper" />
        ))}
      </div>
      <div className="h-[300px] rounded-card-sm bg-paper" />
      <div className="flex flex-col gap-3">
        {ROWS.map((row) => (
          <div key={row} className="h-[52px] rounded-card-sm bg-paper" />
        ))}
      </div>
    </div>
  );
}
