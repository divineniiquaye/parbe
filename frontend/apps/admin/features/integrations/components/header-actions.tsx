import type { ReactNode } from "react";

import type { ProviderSetting } from "@superhost/validation";

import { SendTestDialog } from "./send-test-dialog";

export function headerActions(owner: boolean, settings: readonly ProviderSetting[]): ReactNode {
  return owner ? <SendTestDialog settings={settings} /> : null;
}
