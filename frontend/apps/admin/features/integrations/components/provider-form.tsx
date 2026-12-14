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
  Switch,
  toastManager,
} from "@superhost/ui";
import type { IntegrationProvider, ProviderSetting } from "@superhost/validation";

import { saveProviderAction } from "../actions";
import {
  type ConfigField,
  type ConfigKey,
  PROVIDER_META,
  settingBody,
  WEBHOOK_HELP,
} from "../providers";
import { fieldSentence } from "./field-sentence";
import { ReadOnlyField } from "./read-only-field";
import { SecretField } from "./secret-field";

type Provider = Extract<IntegrationProvider, "plunk" | "appstract_sms">;

export function ProviderForm({
  setting,
  disabled,
  webhookUrl,
}: {
  setting: ProviderSetting;
  disabled: boolean;
  webhookUrl?: string;
}) {
  const provider = setting.provider as Provider;
  const meta = PROVIDER_META[provider];
  const [values, setValues] = useState<Partial<Record<ConfigKey, string>>>(() =>
    Object.fromEntries(meta.fields.map(({ key }) => [key, String(setting.config[key] ?? "")])),
  );
  const [apiKey, setApiKey] = useState("");
  const [signingSecret, setSigningSecret] = useState("");
  const [enabled, setEnabled] = useState(setting.status === "active");

  const save = useCallback(
    async (previous: ActionResult<ProviderSetting> | null, formData: FormData) => {
      const result = await saveProviderAction(provider, previous, formData);
      if (result.ok) toastManager.add({ title: `${meta.name} settings saved`, type: "success" });
      return result;
    },
    [meta.name, provider],
  );
  const [state, formAction, pending] = useActionState<
    ActionResult<ProviderSetting> | null,
    FormData
  >(save, null);
  const errors = state && !state.ok ? state.fields : undefined;

  const setConfigValue = useCallback((key: ConfigKey, value: string) => {
    setValues((current) => ({ ...current, [key]: value }));
  }, []);

  const submit = useCallback(
    (event: FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      const body = settingBody(provider, {
        config: values,
        apiKey,
        webhookSecret: signingSecret,
        enabled,
      });
      const payload = new FormData();
      payload.set("payload", JSON.stringify(body));
      startTransition(() => formAction(payload));
    },
    [apiKey, enabled, formAction, provider, signingSecret, values],
  );

  return (
    // method="post": if the form is ever submitted before the script runs, nothing secret goes into the URL.
    <form noValidate method="post" onSubmit={submit} className="flex flex-col gap-5">
      {meta.fields.map((field) => (
        <ConfigInput
          key={field.key}
          field={field}
          id={`${provider}-${field.key}`}
          value={values[field.key] ?? ""}
          disabled={disabled}
          onChange={setConfigValue}
          error={errors?.[`config.${field.key}`]}
        />
      ))}
      <SecretField
        id={`${provider}-apiKey`}
        label="API key"
        noun="API key"
        last4={setting.secretLast4.apiKey}
        value={apiKey}
        onChange={setApiKey}
        disabled={disabled}
        error={errors?.["secrets.apiKey"]}
      />
      {provider === "appstract_sms" ? (
        <section
          aria-labelledby="appstract-webhook"
          className="flex flex-col gap-5 border-t border-mortar pt-5"
        >
          <h3 id="appstract-webhook" className="m-0 font-sans text-body font-medium text-ink">
            Delivery webhook
          </h3>
          <ReadOnlyField id="appstract-webhook-url" label="Webhook URL" value={webhookUrl ?? ""} />
          <SecretField
            id="appstract-webhookSecret"
            label="Signing secret"
            noun="signing secret"
            help={WEBHOOK_HELP.appstract_sms}
            last4={setting.secretLast4.webhookSecret}
            value={signingSecret}
            onChange={setSigningSecret}
            disabled={disabled}
            error={errors?.["secrets.webhookSecret"]}
            placeholder="whsec_…"
          />
        </section>
      ) : null}
      <EnabledSwitch id={provider} checked={enabled} onChange={setEnabled} disabled={disabled} />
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

export function EnabledSwitch({
  id,
  checked,
  onChange,
  disabled,
}: {
  id: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled: boolean;
}) {
  return (
    <label htmlFor={`${id}-switch`} className="flex min-h-11 cursor-pointer items-center gap-3">
      <Switch
        id={`${id}-switch`}
        checked={checked}
        onCheckedChange={onChange}
        disabled={disabled}
        aria-labelledby={`${id}-enabled`}
        aria-describedby={`${id}-enabled-hint`}
      />
      <span className="flex min-w-0 flex-col">
        <span id={`${id}-enabled`} className="font-sans text-body font-medium text-ink">
          Enabled
        </span>
        <span id={`${id}-enabled-hint`} className="font-sans text-body-sm text-slate">
          On, messages are sent. Off, they are only recorded.
        </span>
      </span>
    </label>
  );
}

function ConfigInput({
  field,
  id,
  value,
  disabled,
  onChange,
  error,
}: {
  field: ConfigField;
  id: string;
  value: string;
  disabled: boolean;
  onChange: (key: ConfigKey, value: string) => void;
  error: string | undefined;
}) {
  const onInput = useCallback(
    (event: ChangeEvent<HTMLInputElement>) => onChange(field.key, event.target.value),
    [field.key, onChange],
  );
  return (
    <Field invalid={Boolean(error)}>
      <FieldLabel htmlFor={id}>{field.label}</FieldLabel>
      <Input
        id={id}
        name={field.key}
        type={field.type}
        value={value}
        onChange={onInput}
        disabled={disabled}
        maxLength={field.maxLength}
        placeholder={field.placeholder}
        autoComplete="off"
        spellCheck={false}
      />
      <FieldDescription>{field.hint}</FieldDescription>
      {error ? <FieldError match>{fieldSentence(field.label, error)}</FieldError> : null}
    </Field>
  );
}
