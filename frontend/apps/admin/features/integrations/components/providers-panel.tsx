import type { ProviderSetting } from "@superhost/validation";

import { orderedSettings } from "../providers";
import { ProviderCard } from "./provider-card";

export function ProvidersPanel({
  settings,
  owner,
  timeZone,
}: {
  settings: readonly ProviderSetting[];
  owner: boolean;
  timeZone: string;
}) {
  const ordered = orderedSettings(settings);
  return (
    <div className="grid min-w-0 gap-6 lg:grid-cols-2">
      {ordered.map((setting) => (
        <ProviderCard
          key={setting.provider}
          setting={setting}
          settings={ordered}
          owner={owner}
          timeZone={timeZone}
        />
      ))}
    </div>
  );
}
