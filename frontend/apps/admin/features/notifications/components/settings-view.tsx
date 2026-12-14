import { SectionHeading } from "@superhost/ui";

import { NO_ROLE_NOTIFICATIONS } from "../audience";
import { PREFERENCES_NOTE } from "../preferences";
import { pushCardMode } from "../push";
import type { Preferences, PushPanel } from "../types";
import { BrowserPushCard } from "./browser-push-card";
import { PreferencesTable } from "./preferences-table";

/*
 * The Settings tab (design-tokens.md §9.6): this browser's push, then what the member gets by email,
 * text and browser. Server-rendered; only the two cards it holds are client components.
 */

const SETUP_NOTE = "Browser push is not set up. An owner can set it up in Integrations.";

export function SettingsView({
  push,
  preferences,
  owner,
  localhost,
}: {
  push: PushPanel;
  preferences: Preferences;
  owner: boolean;
  localhost: boolean;
}) {
  const appId = push.status.appId;
  const mode = pushCardMode(push.status, owner);
  const showSwitch = mode === "switch" && appId !== null;
  const showNote = !showSwitch && owner;
  const hasTopics = preferences.topics.length > 0;

  return (
    <div className="flex min-w-0 flex-col gap-10">
      {showSwitch || showNote ? (
        <section aria-labelledby="browser-notifications" className="flex min-w-0 flex-col gap-4">
          <SectionHeading
            as="h2"
            id="browser-notifications"
            className="text-subheading-lg md:text-subheading-lg"
          >
            Browser notifications
          </SectionHeading>
          {showSwitch ? (
            <BrowserPushCard appId={appId} active={push.status.active} localhost={localhost} />
          ) : (
            <p className="m-0 font-sans text-body-sm text-slate">{SETUP_NOTE}</p>
          )}
        </section>
      ) : null}

      <section aria-labelledby="what-we-send" className="flex min-w-0 flex-col gap-4">
        <SectionHeading
          as="h2"
          id="what-we-send"
          className="text-subheading-lg md:text-subheading-lg"
        >
          What we send you
        </SectionHeading>
        {hasTopics ? (
          <>
            <PreferencesTable preferences={preferences} />
            <p className="m-0 max-w-[60ch] font-sans text-body-sm text-slate">{PREFERENCES_NOTE}</p>
          </>
        ) : (
          <p className="m-0 font-sans text-body text-slate">{NO_ROLE_NOTIFICATIONS}</p>
        )}
      </section>
    </div>
  );
}
