"use client";

import {
  type ChangeEvent,
  type FormEvent,
  startTransition,
  useActionState,
  useCallback,
  useState,
} from "react";

import type { ActionResult } from "@/lib/action-result";
import {
  Button,
  Field,
  FieldDescription,
  FieldError,
  FieldLabel,
  Input,
  Tabs,
  TabsList,
  TabsPanel,
  TabsTab,
  toastManager,
} from "@superhost/ui";
import { oneSignalSettingInput, type ProviderSetting } from "@superhost/validation";

import { saveProviderAction } from "../actions";
import {
  createStreamToken,
  ONESIGNAL_CONFIG_KEYS,
  ONESIGNAL_EVENT_BODY,
  ONESIGNAL_EVENTS,
  oneSignalBody,
  type OneSignalConfigKey,
  WEBHOOK_URL,
} from "../providers";
import { CopyButton } from "./copy-button";
import { fieldSentence } from "./field-sentence";
import { EnabledSwitch } from "./provider-form";
import { ReadOnlyField } from "./read-only-field";
import { SecretField } from "./secret-field";

type Tab = "account" | "email" | "sms" | "push" | "events";

const TAB_LABEL: Record<Tab, string> = {
  account: "Account",
  email: "Email",
  sms: "SMS",
  push: "Push",
  events: "Event stream",
};
const TABS: readonly Tab[] = ["account", "email", "sms", "push", "events"];
const isTab = (value: unknown): value is Tab => TABS.some((tab) => tab === value);

const FIELD_TAB: Record<string, Tab> = {
  "config.appId": "account",
  "secrets.apiKey": "account",
  "config.emailFromAddress": "email",
  "config.emailFromName": "email",
  "config.emailReplyTo": "email",
  "config.smsFrom": "sms",
  "config.smsFromOtp": "sms",
  "config.adminAppId": "push",
  "secrets.adminApiKey": "push",
  "secrets.eventStreamToken": "events",
};

const ONESIGNAL_STREAM_URL = WEBHOOK_URL.onesignal ?? "";

export function OneSignalForm({
  setting,
  disabled,
}: {
  setting: ProviderSetting;
  disabled: boolean;
}) {
  const [tab, setTab] = useState<Tab>("account");
  const [config, setConfig] = useState<Record<OneSignalConfigKey, string>>(
    () =>
      Object.fromEntries(
        ONESIGNAL_CONFIG_KEYS.map((key) => [key, String(setting.config[key] ?? "")]),
      ) as Record<OneSignalConfigKey, string>,
  );
  const [apiKey, setApiKey] = useState("");
  const [adminApiKey, setAdminApiKey] = useState("");
  const [streamToken, setStreamToken] = useState("");
  const [enabled, setEnabled] = useState(setting.status === "active");

  const save = useCallback(
    async (previous: ActionResult<ProviderSetting> | null, formData: FormData) => {
      const result = await saveProviderAction("onesignal", previous, formData);
      if (result.ok) {
        toastManager.add({ title: "OneSignal settings saved", type: "success" });
      } else if (result.fields) {
        // Open the first tab that holds a refused field, so the problem is on screen.
        const first = Object.keys(result.fields)
          .map((key) => FIELD_TAB[key])
          .find(Boolean);
        if (first) setTab(first);
      }
      return result;
    },
    [],
  );
  const [state, formAction, pending] = useActionState<
    ActionResult<ProviderSetting> | null,
    FormData
  >(save, null);
  // Refusals from this page's own schema, shown until the next save; the API's refusals follow them.
  const [localErrors, setLocalErrors] = useState<Record<string, string>>({});
  const errors =
    Object.keys(localErrors).length > 0
      ? localErrors
      : state && !state.ok
        ? state.fields
        : undefined;

  const selectTab = useCallback((value: unknown) => {
    if (isTab(value)) setTab(value);
  }, []);
  const setConfigValue = useCallback(
    (key: OneSignalConfigKey, value: string) =>
      setConfig((current) => ({ ...current, [key]: value })),
    [],
  );

  const submit = useCallback(
    (event: FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      const body = oneSignalBody({
        config,
        apiKey,
        adminApiKey,
        eventStreamToken: streamToken,
        enabled,
      });
      // The same schema the server reads: a refused field is named as the API names it and nothing is sent.
      const checked = oneSignalSettingInput.safeParse(body);
      if (!checked.success) {
        const fields: Record<string, string> = {};
        for (const issue of checked.error.issues) {
          const key = issue.path.join(".");
          if (key && fields[key] === undefined) fields[key] = issue.message;
        }
        setLocalErrors(fields);
        const opened = Object.keys(fields)
          .map((key) => FIELD_TAB[key])
          .find(Boolean);
        if (opened) setTab(opened);
        return;
      }
      setLocalErrors({});
      const payload = new FormData();
      payload.set("payload", JSON.stringify(body));
      startTransition(() => formAction(payload));
    },
    [adminApiKey, apiKey, config, enabled, formAction, streamToken],
  );

  return (
    <form noValidate method="post" onSubmit={submit} className="flex flex-col gap-5">
      <Tabs value={tab} onValueChange={selectTab} className="flex flex-col gap-5">
        <TabsList aria-label="OneSignal settings">
          {TABS.map((name) => (
            <TabsTab key={name} value={name}>
              {TAB_LABEL[name]}
            </TabsTab>
          ))}
        </TabsList>

        <TabsPanel value={tab} className="flex flex-col gap-5">
          {tab === "account" ? (
            <>
              <ConfigInput
                id="onesignal-appId"
                field="appId"
                label="App ID"
                type="text"
                value={config.appId}
                placeholder="e.g. 5f0e2a4c-8b1d-4c3e-9a7f-2d6b1c0e9f81"
                hint="The website app's ID. It is public: the page SDK carries it. Needed to switch OneSignal on."
                disabled={disabled}
                onChange={setConfigValue}
                error={errors?.["config.appId"]}
              />
              <SecretField
                id="onesignal-apiKey"
                label="App API key"
                noun="App API key"
                help="Starts with os_v2_app_."
                placeholder="os_v2_app_…"
                last4={setting.secretLast4.apiKey}
                value={apiKey}
                onChange={setApiKey}
                disabled={disabled}
                error={errors?.["secrets.apiKey"]}
              />
            </>
          ) : null}

          {tab === "email" ? (
            <>
              <ConfigInput
                id="onesignal-emailFromAddress"
                field="emailFromAddress"
                label="From address"
                type="email"
                value={config.emailFromAddress}
                placeholder="e.g. bookings@ebaarhomes.com"
                hint="Needed before email can go through OneSignal. Its domain must be verified in OneSignal."
                disabled={disabled}
                onChange={setConfigValue}
                error={errors?.["config.emailFromAddress"]}
              />
              <ConfigInput
                id="onesignal-emailFromName"
                field="emailFromName"
                label="From name"
                type="text"
                value={config.emailFromName}
                placeholder="e.g. Ebaar Homes"
                hint="Left blank, it is Ebaar Homes."
                maxLength={100}
                disabled={disabled}
                onChange={setConfigValue}
                error={errors?.["config.emailFromName"]}
              />
              <ConfigInput
                id="onesignal-emailReplyTo"
                field="emailReplyTo"
                label="Reply-to"
                type="email"
                value={config.emailReplyTo}
                placeholder="e.g. name@example.com"
                hint="Optional."
                disabled={disabled}
                onChange={setConfigValue}
                error={errors?.["config.emailReplyTo"]}
              />
            </>
          ) : null}

          {tab === "sms" ? (
            <>
              <ConfigInput
                id="onesignal-smsFrom"
                field="smsFrom"
                label="SMS sender"
                type="text"
                value={config.smsFrom}
                placeholder="MG… or +233…"
                hint="Needed before text messages can go through OneSignal. A OneSignal messaging service id (MG…) or an E.164 number."
                disabled={disabled}
                onChange={setConfigValue}
                error={errors?.["config.smsFrom"]}
              />
              <p className="m-0 font-sans text-body-sm text-slate">
                RCS is used automatically when your OneSignal sender has an approved RCS resource.
                Otherwise OneSignal sends SMS.
              </p>
              <ConfigInput
                id="onesignal-smsFromOtp"
                field="smsFromOtp"
                label="Sender for codes"
                type="text"
                value={config.smsFromOtp}
                placeholder="MG… or +233…"
                hint="Optional. Sign-in codes use this sender when it is set, otherwise the sender above."
                disabled={disabled}
                onChange={setConfigValue}
                error={errors?.["config.smsFromOtp"]}
              />
            </>
          ) : null}

          {tab === "push" ? (
            <>
              <p className="m-0 font-sans text-body-sm text-slate">
                Browser push needs one OneSignal app per site: ebaarhomes.com and
                app.ebaarhomes.com.
              </p>
              <ConfigInput
                id="onesignal-adminAppId"
                field="adminAppId"
                label="Admin App ID"
                type="text"
                value={config.adminAppId}
                placeholder="e.g. 5f0e2a4c-8b1d-4c3e-9a7f-2d6b1c0e9f81"
                hint="The admin app's ID. Without it, staff push is hidden."
                disabled={disabled}
                onChange={setConfigValue}
                error={errors?.["config.adminAppId"]}
              />
              <SecretField
                id="onesignal-adminApiKey"
                label="Admin App API key"
                noun="admin App API key"
                help="Starts with os_v2_app_."
                placeholder="os_v2_app_…"
                last4={setting.secretLast4.adminApiKey}
                value={adminApiKey}
                onChange={setAdminApiKey}
                disabled={disabled}
                error={errors?.["secrets.adminApiKey"]}
              />
            </>
          ) : null}

          {tab === "events" ? (
            <>
              <ReadOnlyField
                id="onesignal-stream-url"
                label="Event Stream URL"
                value={setting.webhook?.url ?? ONESIGNAL_STREAM_URL}
                hint="Paste it into OneSignal under Data, Event streams, as a POST."
              />
              <div className="flex flex-col gap-2">
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <span className="font-sans text-body-sm font-medium text-ink">
                    Event Stream body
                  </span>
                  <CopyButton text={ONESIGNAL_EVENT_BODY} label="Copy body" />
                </div>
                <pre className="m-0 overflow-x-auto rounded-btn-sm bg-mist p-3 font-mono text-caption text-ink">
                  {ONESIGNAL_EVENT_BODY}
                </pre>
                <p className="m-0 font-sans text-body-sm text-slate">Events: {ONESIGNAL_EVENTS}.</p>
              </div>
              <StreamTokenField
                last4={setting.secretLast4.eventStreamToken}
                token={streamToken}
                onChange={setStreamToken}
                disabled={disabled}
                error={errors?.["secrets.eventStreamToken"]}
              />
            </>
          ) : null}
        </TabsPanel>
      </Tabs>

      <EnabledSwitch id="onesignal" checked={enabled} onChange={setEnabled} disabled={disabled} />
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div aria-live="polite" className="min-h-5 font-sans text-body-sm text-danger">
          {state && !state.ok ? state.error : null}
        </div>
        <Button type="submit" loading={pending} disabled={disabled}>
          Save
        </Button>
      </div>
    </form>
  );
}

function ConfigInput({
  id,
  field,
  label,
  type,
  value,
  placeholder,
  hint,
  maxLength = 254,
  disabled,
  onChange,
  error,
}: {
  id: string;
  field: OneSignalConfigKey;
  label: string;
  type: "text" | "email";
  value: string;
  placeholder: string;
  hint: string;
  maxLength?: number;
  disabled: boolean;
  onChange: (key: OneSignalConfigKey, value: string) => void;
  error: string | undefined;
}) {
  const onInput = useCallback(
    (event: ChangeEvent<HTMLInputElement>) => onChange(field, event.target.value),
    [field, onChange],
  );
  return (
    <Field invalid={Boolean(error)}>
      <FieldLabel htmlFor={id}>{label}</FieldLabel>
      <Input
        id={id}
        name={field}
        type={type}
        value={value}
        onChange={onInput}
        disabled={disabled}
        maxLength={maxLength}
        placeholder={placeholder}
        autoComplete="off"
        spellCheck={false}
        className={field === "appId" || field === "adminAppId" ? "font-mono" : undefined}
      />
      <FieldDescription>{hint}</FieldDescription>
      {error ? <FieldError match>{fieldSentence(label, error)}</FieldError> : null}
    </Field>
  );
}

// The stream token: a stored one is masked; while one is being made it is shown, so the owner can
// copy it into OneSignal before saving.
// It goes to the API only in the save action and is never shown after it.
function StreamTokenField({
  last4,
  token,
  onChange,
  disabled,
  error,
}: {
  last4: string | undefined;
  token: string;
  onChange: (value: string) => void;
  disabled: boolean;
  error: string | undefined;
}) {
  const [replacing, setReplacing] = useState(false);
  const editing = !last4 || replacing;
  const onInput = useCallback(
    (event: ChangeEvent<HTMLInputElement>) => onChange(event.target.value),
    [onChange],
  );
  const generate = useCallback(() => onChange(createStreamToken()), [onChange]);
  const onReplace = useCallback(() => setReplacing(true), []);
  const onKeep = useCallback(() => {
    setReplacing(false);
    onChange("");
  }, [onChange]);

  if (!editing) {
    return (
      <Field invalid={Boolean(error)}>
        <FieldLabel htmlFor="onesignal-eventStreamToken">Stream token</FieldLabel>
        <div className="flex flex-wrap gap-3">
          <Input
            id="onesignal-eventStreamToken"
            readOnly
            value=""
            placeholder={`•••• ${last4}`}
            type="password"
            disabled={disabled}
            className="min-w-0 flex-1"
          />
          {disabled ? null : (
            <Button variant="ghost" size="sm" onClick={onReplace}>
              Replace
            </Button>
          )}
        </div>
        <FieldDescription>
          Stream token ending {last4} is stored. It is never shown again.
        </FieldDescription>
        {error ? <FieldError match>{fieldSentence("Stream token", error)}</FieldError> : null}
      </Field>
    );
  }
  return (
    <Field invalid={Boolean(error)}>
      <FieldLabel htmlFor="onesignal-eventStreamToken">Stream token</FieldLabel>
      <div className="flex flex-wrap gap-3">
        <Input
          id="onesignal-eventStreamToken"
          value={token}
          onChange={onInput}
          disabled={disabled}
          maxLength={200}
          placeholder="Generate a token, or paste one"
          autoComplete="off"
          spellCheck={false}
          className="min-w-0 flex-1 font-mono"
        />
        <Button variant="ghost" size="sm" disabled={disabled} onClick={generate}>
          Generate
        </Button>
        {token ? <CopyButton text={token} label="Copy token" disabled={disabled} /> : null}
        {last4 ? (
          <Button variant="ghost" size="sm" disabled={disabled} onClick={onKeep}>
            Keep current
          </Button>
        ) : null}
      </div>
      <FieldDescription>
        {token
          ? "Copy this token into OneSignal before you save. It is not shown again."
          : "Generate a token, then paste it into OneSignal's Event Stream header. Blank keeps the stored token."}
      </FieldDescription>
      {error ? <FieldError match>{fieldSentence("Stream token", error)}</FieldError> : null}
    </Field>
  );
}
