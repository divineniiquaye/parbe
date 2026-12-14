const TILES = [0, 1, 2, 3, 4, 5];

export default function Loading() {
  return (
    <div role="status" aria-busy="true" className="flex flex-col gap-6">
      <span className="sr-only">Loading</span>
      <div className="flex flex-col gap-3">
        <div className="h-3 w-40 rounded-btn-sm bg-mist" />
        <div className="h-10 w-72 rounded-btn-sm bg-mist md:h-12" />
      </div>
      <div className="h-[120px] rounded-card-sm bg-paper" />
      <div className="grid grid-cols-[minmax(0,1fr)] gap-4 sm:grid-cols-[repeat(2,minmax(0,1fr))] xl:grid-cols-[repeat(3,minmax(0,1fr))]">
        {TILES.map((tile) => (
          <div key={tile} className="h-[120px] rounded-card-sm bg-paper" />
        ))}
      </div>
      <div className="grid grid-cols-[minmax(0,1fr)] gap-6 xl:grid-cols-[minmax(0,1fr)_360px]">
        <div className="flex flex-col gap-6">
          <div className="h-[260px] rounded-card-sm bg-paper" />
          <div className="h-[180px] rounded-card-sm bg-paper" />
        </div>
        <div className="flex flex-col gap-6">
          <div className="h-[280px] rounded-card-sm bg-paper" />
          <div className="h-[220px] rounded-card-sm bg-paper" />
        </div>
      </div>
    </div>
  );
}
