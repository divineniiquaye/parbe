export default function NotificationsLoading() {
  return (
    <div role="status" aria-busy="true" className="flex flex-col gap-8">
      <span className="sr-only">Loading notifications</span>
      <div className="flex flex-col gap-3">
        <div className="h-3 w-24 rounded-btn-sm bg-mist" />
        <div className="h-10 w-48 rounded-btn-sm bg-mist md:h-12" />
      </div>
      <div className="h-11 w-full max-w-xs rounded-pill bg-mist" />
      <div className="flex flex-col gap-3 rounded-card-sm bg-paper p-4">
        <div className="h-16 rounded-btn-sm bg-mist" />
        <div className="h-16 rounded-btn-sm bg-mist" />
        <div className="h-16 rounded-btn-sm bg-mist" />
      </div>
    </div>
  );
}
