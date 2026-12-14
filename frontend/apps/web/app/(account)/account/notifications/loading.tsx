import { Card, MonoLabel } from "@superhost/ui";

export default function NotificationsLoading() {
  return (
    <div
      aria-busy="true"
      aria-live="polite"
      className="mx-auto flex w-full max-w-[720px] flex-col gap-4 px-4 py-10 md:px-6 md:py-16"
    >
      <MonoLabel>04 / Account</MonoLabel>
      <p className="m-0 font-sans text-body-sm text-slate">Loading your notifications…</p>
      <Card className="flex flex-col gap-4">
        <div className="h-11 w-2/3 rounded-btn-sm bg-mist" />
        <div className="h-16 w-full rounded-btn-sm bg-mist" />
        <div className="h-16 w-full rounded-btn-sm bg-mist" />
      </Card>
      <Card className="flex flex-col gap-4">
        <div className="h-11 w-1/2 rounded-btn-sm bg-mist" />
      </Card>
      <Card className="flex flex-col gap-4">
        <div className="h-11 w-1/2 rounded-btn-sm bg-mist" />
        <div className="h-32 w-full rounded-btn-sm bg-mist" />
      </Card>
    </div>
  );
}
