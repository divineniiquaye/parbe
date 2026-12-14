export default function MessagesLoading() {
  return (
    <div role="status" aria-busy="true" className="flex flex-col gap-8">
      <span className="sr-only">Loading messages</span>
      <div className="flex flex-col gap-3">
        <div className="h-3 w-24 rounded-btn-sm bg-mist" />
        <div className="h-10 w-48 rounded-btn-sm bg-mist md:h-12" />
      </div>
      <div className="h-11 w-full max-w-sm rounded-pill bg-mist sm:w-72" />
      <div className="grid min-h-[26rem] gap-4 h-[calc(100dvh-16rem)] min-[1024px]:grid-cols-[340px_minmax(0,1fr)]">
        <div className="rounded-card-sm bg-paper" />
        <div className="hidden rounded-card-sm bg-paper min-[1024px]:block" />
      </div>
    </div>
  );
}
