import { formatInstant } from "@/lib/dates";
import { Card, MonoLabel, SectionHeading, StatusPill, Tag } from "@superhost/ui";
import type { ProviderSetting } from "@superhost/validation";

import {
  modeNote,
  paystackModeNote,
  paystackModeOf,
  pillStatus,
  PROVIDER_META,
  testBlocker,
  type TestProvider,
  WEBHOOK_URL,
} from "../providers";
import { OneSignalForm } from "./onesignal-form";
import { PaystackForm } from "./paystack-form";
import { ProviderForm } from "./provider-form";
import { SendTestDialog } from "./send-test-dialog";
import { TestConnectionButton } from "./test-connection-button";

export function ProviderCard({
  setting,
  settings,
  owner,
  timeZone,
}: {
  setting: ProviderSetting;
  settings: readonly ProviderSetting[];
  owner: boolean;
  timeZone: string;
}) {
  const meta = PROVIDER_META[setting.provider];
  const headingId = `provider-${setting.provider}-heading`;
  const pill = pillStatus(setting);
  const note = modeNote(setting);
  const disabled = !owner;
  const paystack = setting.provider === "paystack";

  return (
    <Card
      as="section"
      size="sm"
      id={`provider-${setting.provider}`}
      aria-labelledby={headingId}
      className="flex min-w-0 w-full scroll-mt-24 flex-col gap-5"
    >
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="flex min-w-0 flex-col gap-1">
          <SectionHeading
            as="h2"
            id={headingId}
            className="text-subheading-lg md:text-subheading-lg"
          >
            {meta.name}
          </SectionHeading>
          <p className="m-0 font-sans text-body-sm text-slate">{meta.role}</p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          {paystack ? (
            <Tag className={paystackModeOf(setting) === "test" ? "bg-mist text-slate" : undefined}>
              {paystackModeOf(setting) === "live" ? "Live mode" : "Test mode"}
            </Tag>
          ) : null}
          {pill === "active" && paystack ? null : <StatusPill domain="provider" status={pill} />}
        </div>
      </div>

      <p className="m-0 break-words font-sans text-body-sm text-slate [overflow-wrap:anywhere]">
        {meta.purpose}
      </p>
      {paystack ? (
        <p className="m-0 rounded-btn-sm bg-mist p-3 font-sans text-body-sm text-slate">
          {paystackModeNote(setting)}
        </p>
      ) : null}
      {note ? (
        <p className="m-0 rounded-btn-sm bg-mist p-3 font-sans text-body-sm text-slate">{note}</p>
      ) : null}

      {setting.provider === "onesignal" ? (
        // Remounts when the saved settings change, so every input shows what is stored.
        <OneSignalForm key={savedKey(setting)} setting={setting} disabled={disabled} />
      ) : paystack ? (
        <PaystackForm key={savedKey(setting)} setting={setting} disabled={disabled} />
      ) : (
        <ProviderForm
          key={savedKey(setting)}
          setting={setting}
          disabled={disabled}
          webhookUrl={setting.webhook?.url ?? WEBHOOK_URL[setting.provider]}
        />
      )}

      <div className="mt-auto flex flex-wrap items-end justify-between gap-4 border-t border-mortar pt-4">
        <LastTest setting={setting} timeZone={timeZone} />
        {owner ? (
          paystack ? (
            <TestConnectionButton provider={setting.provider} blocker={testBlocker(setting)} />
          ) : (
            <SendTestDialog settings={settings} provider={setting.provider as TestProvider} />
          )
        ) : null}
      </div>
    </Card>
  );
}

function savedKey(setting: ProviderSetting): string {
  return JSON.stringify([
    setting.status,
    setting.config,
    setting.secretLast4,
    setting.webhook ?? null,
  ]);
}

function LastTest({ setting, timeZone }: { setting: ProviderSetting; timeZone: string }) {
  const { lastTestedAt, lastTestError } = setting;
  return (
    <div className="flex min-w-0 flex-col gap-1 font-sans text-body-sm">
      {lastTestedAt === null ? (
        <MonoLabel>Not tested yet</MonoLabel>
      ) : (
        <MonoLabel className={lastTestError ? "text-danger" : undefined}>
          {`Last tested ${formatInstant(lastTestedAt, timeZone)}`}
        </MonoLabel>
      )}
      {lastTestError ? <span className="break-words text-slate">{lastTestError}</span> : null}
    </div>
  );
}
