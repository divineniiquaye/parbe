"use client";

import Link from "next/link";
import {
  type FormEvent,
  startTransition,
  useActionState,
  useCallback,
  useMemo,
  useState,
} from "react";

import type { ActionResult } from "@/lib/action-result";
import {
  Button,
  buttonClass,
  cn,
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogTitle,
  DialogTrigger,
  Field,
  FieldError,
  FieldLabel,
  Input,
  PhoneInput,
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
  StatusPill,
} from "@superhost/ui";
import type { ProviderSetting, ProviderTestResult } from "@superhost/validation";

import { testProviderAction } from "../actions";
import { LOG_SECTION_ID } from "../delivery-log";
import {
  hasStoredKey,
  TEST_PROVIDERS,
  testBlocker,
  testBody,
  type TestChannel,
  type TestProvider,
  testTargets,
} from "../providers";
import { tabHref } from "../tabs";
import { fieldSentence } from "./field-sentence";

const PROVIDER_LABEL: Record<TestProvider, string> = {
  plunk: "Plunk",
  appstract_sms: "AppStract SMS",
  onesignal: "OneSignal",
};

const CHANNEL_CHOICES: readonly { value: TestChannel; label: string }[] = [
  { value: "email", label: "Email" },
  { value: "sms", label: "SMS" },
  { value: "push", label: "Browser push" },
];

const GHANA_RULE = "Use a Ghana mobile number, such as 024 123 4567 or +233 24 123 4567.";
const GHANA_PREFIXES: readonly string[] = ["+233"];

export function SendTestDialog({
  settings,
  provider,
}: {
  // The saved settings.
  // The dialog reads which keys are saved and the sender fields; it never sees a key value.
  settings: readonly ProviderSetting[];
  provider?: TestProvider;
}) {
  const fixed = provider ? settings.find((setting) => setting.provider === provider) : undefined;
  const fixedBlocked = provider !== undefined && (!fixed || !hasStoredKey(fixed));
  const hintId = provider ? `${provider}-test-hint` : "integrations-test-hint";
  return (
    <>
      <Dialog>
        <DialogTrigger
          disabled={fixedBlocked}
          aria-describedby={fixedBlocked ? hintId : undefined}
          className={cn(buttonClass({ variant: "ghost", size: "sm" }), "min-h-11")}
        >
          {provider ? "Test" : "Send test"}
        </DialogTrigger>
        <DialogContent>
          <DialogTitle>
            {provider ? `Test ${PROVIDER_LABEL[provider]}` : "Send a test message"}
          </DialogTitle>
          <DialogDescription>
            Sends one fixed message with the saved settings, even while the provider is off. Five
            tests an hour.
          </DialogDescription>
          {/* The popup unmounts on close, so each opening starts with an empty form. */}
          <TestForm settings={settings} provider={provider} />
        </DialogContent>
      </Dialog>
      {fixedBlocked ? (
        <p id={hintId} className="m-0 basis-full font-sans text-body-sm text-slate">
          Save an API key before sending a test.
        </p>
      ) : null}
    </>
  );
}

function isTestProvider(value: unknown): value is TestProvider {
  return TEST_PROVIDERS.some((name) => name === value);
}

function isChannel(value: unknown): value is TestChannel {
  return CHANNEL_CHOICES.some((choice) => choice.value === value);
}

function TestForm({
  settings,
  provider: fixedProvider,
}: {
  settings: readonly ProviderSetting[];
  provider?: TestProvider;
}) {
  const targets = useMemo(() => testTargets(settings), [settings]);
  const choices = useMemo(
    () =>
      targets.map((entry) => ({ value: entry.provider, label: PROVIDER_LABEL[entry.provider] })),
    [targets],
  );
  const [chosen, setChosen] = useState<TestProvider | undefined>(
    fixedProvider ?? targets[0]?.provider,
  );
  const [channel, setChannel] = useState<TestChannel>("email");
  const provider = fixedProvider ?? chosen;
  const setting = settings.find((entry) => entry.provider === provider);
  const blocker =
    provider && setting
      ? testBlocker(setting, provider === "onesignal" ? channel : undefined)
      : "No provider has a key saved yet. Save one under Providers first.";

  const send = useCallback(
    (previous: ActionResult<ProviderTestResult> | null, formData: FormData) =>
      provider
        ? testProviderAction(provider, previous, formData)
        : Promise.resolve<ActionResult<ProviderTestResult>>({
            ok: false,
            error: "No provider has a key saved yet.",
          }),
    [provider],
  );
  const [state, formAction, pending] = useActionState<
    ActionResult<ProviderTestResult> | null,
    FormData
  >(send, null);

  const submit = useCallback(
    (event: FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      if (!provider) return;
      const to = String(new FormData(event.currentTarget).get("to") ?? "");
      const payload = new FormData();
      payload.set("payload", JSON.stringify(testBody(provider, channel, to)));
      startTransition(() => formAction(payload));
    },
    [channel, formAction, provider],
  );

  const onProvider = useCallback((value: unknown) => {
    if (isTestProvider(value)) setChosen(value);
  }, []);
  const onChannel = useCallback((value: unknown) => {
    if (isChannel(value)) setChannel(value);
  }, []);

  const fieldError = state && !state.ok ? state.fields?.to : undefined;
  const result = state && state.ok ? state.data : null;

  return (
    <form noValidate method="post" onSubmit={submit} className="mt-4 flex flex-col gap-4">
      {fixedProvider ? null : (
        <Field>
          <FieldLabel>Provider</FieldLabel>
          <Select
            items={choices}
            value={provider ?? null}
            onValueChange={onProvider}
            disabled={targets.length === 0}
          >
            <SelectTrigger>
              <SelectValue placeholder="No provider has a key yet" />
            </SelectTrigger>
            <SelectContent>
              {targets.map((entry) => (
                <SelectItem key={entry.provider} value={entry.provider}>
                  {PROVIDER_LABEL[entry.provider]}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </Field>
      )}

      {provider === "onesignal" ? (
        <Field>
          <FieldLabel>Channel</FieldLabel>
          <Select items={CHANNEL_CHOICES} value={channel} onValueChange={onChannel}>
            <SelectTrigger>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {CHANNEL_CHOICES.map((choice) => (
                <SelectItem key={choice.value} value={choice.value}>
                  {choice.label}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </Field>
      ) : null}

      {provider === undefined ? null : (
        <Recipient provider={provider} channel={channel} error={fieldError} />
      )}

      {blocker ? <p className="m-0 font-sans text-body-sm text-slate">{blocker}</p> : null}

      <div aria-live="polite" className="min-h-5 font-sans text-body-sm">
        {state && !state.ok ? <p className="m-0 text-danger">{state.error}</p> : null}
        {result ? <TestOutcome result={result} /> : null}
      </div>

      <div className="flex flex-wrap justify-end gap-3">
        <DialogClose className={cn(buttonClass({ variant: "ghost", size: "sm" }), "min-h-11")}>
          Close
        </DialogClose>
        <Button type="submit" size="sm" loading={pending} disabled={blocker !== null}>
          Send test message
        </Button>
      </div>
    </form>
  );
}

function Recipient({
  provider,
  channel,
  error,
}: {
  provider: TestProvider;
  channel: TestChannel;
  error: string | undefined;
}) {
  if (provider === "onesignal" && channel === "push") {
    return (
      <p className="m-0 font-sans text-body-sm text-slate">
        We send it to your own browsers that have notifications on.
      </p>
    );
  }
  if (provider === "appstract_sms") {
    return (
      <PhoneInput
        name="to"
        label="Send to (Ghana mobile number)"
        defaultCountry="GH"
        allowedPrefixes={GHANA_PREFIXES}
        countryRuleMessage={GHANA_RULE}
        error={error ? fieldSentence("The recipient", error) : null}
      />
    );
  }
  if (provider === "onesignal" && channel === "sms") {
    return (
      <PhoneInput
        name="to"
        label="Send to (phone number)"
        defaultCountry="GH"
        error={error ? fieldSentence("The recipient", error) : null}
      />
    );
  }
  return (
    <Field invalid={Boolean(error)}>
      <FieldLabel>Send to (email)</FieldLabel>
      <Input
        name="to"
        type="email"
        autoComplete="off"
        maxLength={254}
        placeholder="e.g. name@example.com"
      />
      {error ? <FieldError match>{fieldSentence("The recipient", error)}</FieldError> : null}
    </Field>
  );
}

function TestOutcome({ result }: { result: ProviderTestResult }) {
  if (!result.ok) {
    return (
      <p className="m-0 break-words text-danger">
        Test failed: {result.error ?? "the provider refused the message."}
      </p>
    );
  }
  return (
    <div className="flex flex-col gap-3 rounded-btn-sm bg-sandy p-3 text-ink">
      <div className="flex flex-wrap items-center gap-3">
        <StatusPill domain="notification.status" status={result.status} />
        <span>{OUTCOME_SENTENCE[result.status] ?? "Test sent. Check the inbox."}</span>
      </div>
      <Link
        href={tabHref("delivery-log", LOG_SECTION_ID)}
        className="inline-flex min-h-11 items-center font-sans text-body-sm font-medium underline underline-offset-4"
      >
        View in log
      </Link>
    </div>
  );
}

const OUTCOME_SENTENCE: Partial<Record<string, string>> = {
  queued: "Test accepted and queued. Accepted is not delivered, so check the phone.",
  sent: "Test sent. Check the inbox.",
  logged: "Logged, not sent. The provider is not live, so nothing left the app.",
  failed: "The provider did not accept the test.",
};
