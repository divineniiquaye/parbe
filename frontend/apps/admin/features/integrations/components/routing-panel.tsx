import { ApiError } from "@/lib/api";
import { EmptyState } from "@superhost/ui";

import { listNotificationSettings } from "../queries";
import { RouteCheck } from "./route-check";
import { RoutingForm } from "./routing-form";

export async function RoutingPanel({ owner }: { owner: boolean }) {
  const settings = await listNotificationSettings().catch((error: unknown) => {
    if (error instanceof ApiError) return error;
    throw error;
  });
  if (settings instanceof ApiError) {
    return (
      <div role="alert">
        <EmptyState label="Not loaded">
          The routing settings did not load. Reload the page to try again.
        </EmptyState>
      </div>
    );
  }
  return (
    <div className="flex min-w-0 flex-col gap-6">
      <RoutingForm settings={settings} owner={owner} />
      <RouteCheck owner={owner} />
    </div>
  );
}
