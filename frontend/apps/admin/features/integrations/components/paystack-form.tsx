"use client";

import { useRouter } from "next/navigation";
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
  Tabs,
  TabsList,
  TabsPanel,
  TabsTab,
  toastManager,
} from "@superhost/ui";
import {
  type PaystackMode,
  paystackSettingInput,
  type ProviderSetting,
} from "@superhost/validation";

import { saveProviderAction } from "../actions";
import { paystackKeyLast4, paystackModeOf } from "../providers";

const PROVIDER = "paystack";

export function PaystackForm({
  setting,
  disabled,
}: {
  setting: ProviderSetting;
  disabled: boolean;
}) {
  const router = useRouter();
  const savedMode = paystackModeOf(setting);
  const [mode, setMode] = useState<PaystackMode>(savedMode);
  const [testKey, setTestKey] = useState("");
  const [liveKey, setLiveKey] = useState("");
  const [enabled, setEnabled] = useState(setting.status === "active");

  const save = useCallback(
    async (previous: ActionResult<ProviderSetting> | null, formData: FormData) => {
      const result = await saveProviderAction(PROVIDER, previous, formData);
      if (result.ok) {
        setTestKey("");
        setLiveKey("");
        toastManager.add({ title: "Payment settings saved", type: "success" });
        router.refresh();
      }
      return result;
    },
    [router],
  );
  const [state, formAction, pending] = useActionState<
    ActionResult<ProviderSetting> | null,
    FormData
  >(save, null);

  const onTestKey = useCallback(
    (event: ChangeEvent<HTMLInputElement>) => setTestKey(event.target.value),
    [],
  );
  const onLiveKey = useCallback(
    (event: ChangeEvent<HTMLInputElement>) => setLiveKey(event.target.value),
    [],
  );
  const onModeChange = useCallback((value: unknown) => {
    if (value === "test" || value === "live") setMode(value);
  }, []);
  const onEnabledChange = useCallback((checked: boolean) => setEnabled(checked), []);

  const submit = useCallback(
    (event: FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      const secrets = {
        ...(testKey.trim() ? { testApiKey: testKey.trim() } : {}),
        ...(liveKey.trim() ? { liveApiKey: liveKey.trim() } : {}),
      };
      const body = paystackSettingInput.safeParse({
        config: { mode },
        ...(Object.keys(secrets).length > 0 ? { secrets } : {}),
        enabled,
      });
      if (!body.success) {
        toastManager.add({
          title: "Check the keys",
          description: body.error.issues[0]?.message ?? "Use the key for the selected mode.",
          type: "error",
        });
        return;
      }
      const payload = new FormData();
      payload.set("payload", JSON.stringify(body.data));
      startTransition(() => formAction(payload));
    },
    [enabled, formAction, liveKey, mode, testKey],
  );

  const fields = state && !state.ok ? state.fields : undefined;
  const selectedKey = paystackKeyLast4(setting, mode);
  const selectedLabel = mode === "live" ? "live" : "test";

  return (
    <form noValidate method="post" onSubmit={submit} className="flex flex-col gap-5">
      <Tabs value={mode} onValueChange={onModeChange} className="flex flex-col gap-4">
        <TabsList aria-label="Paystack key mode">
          <TabsTab value="test">Test mode</TabsTab>
          <TabsTab value="live">Live mode</TabsTab>
        </TabsList>

        <TabsPanel value="test" className="outline-none">
          <KeyField
            disabled={disabled}
            mode="test"
            value={testKey}
            last4={setting.secretLast4.testApiKey}
            legacyLast4={setting.secretLast4.apiKey}
            onChange={onTestKey}
            error={fields?.["secrets.testApiKey"] ?? fields?.["secrets.apiKey"]}
          />
        </TabsPanel>
        <TabsPanel value="live" className="outline-none">
          <KeyField
            disabled={disabled}
            mode="live"
            value={liveKey}
            last4={setting.secretLast4.liveApiKey}
            onChange={onLiveKey}
            error={fields?.["secrets.liveApiKey"]}
          />
        </TabsPanel>
      </Tabs>

      <p className="m-0 rounded-btn-sm bg-mist p-3 font-sans text-body-sm text-slate">
        Active now:{" "}
        <strong className="font-medium text-ink">
          {savedMode === "live" ? "Live mode" : "Test mode"}
        </strong>
        {mode === savedMode ? (
          "."
        ) : (
          <>
            . Saving this form switches payments to{" "}
            <strong className="font-medium text-ink">{selectedLabel} mode</strong>.
          </>
        )}
      </p>

      <label
        htmlFor={`${PROVIDER}-enabled`}
        className="flex min-h-11 cursor-pointer items-center gap-3"
      >
        <Switch
          id={`${PROVIDER}-enabled`}
          checked={enabled}
          disabled={disabled}
          onCheckedChange={onEnabledChange}
          aria-labelledby={`${PROVIDER}-enabled-label`}
          aria-describedby={`${PROVIDER}-enabled-hint`}
        />
        <span className="flex min-w-0 flex-col">
          <span
            id={`${PROVIDER}-enabled-label`}
            className="font-sans text-body font-medium text-ink"
          >
            Enabled
          </span>
          <span id={`${PROVIDER}-enabled-hint`} className="font-sans text-body-sm text-slate">
            On, guests can pay through Paystack. Off, online payment is unavailable.
          </span>
        </span>
      </label>

      <div className="flex flex-wrap items-center justify-between gap-4">
        <div aria-live="polite" className="min-h-5 font-sans text-body-sm text-danger">
          {state && !state.ok ? state.error : null}
        </div>
        <Button type="submit" loading={pending} disabled={disabled}>
          Save payments
        </Button>
      </div>

      {selectedKey ? null : (
        <p className="m-0 font-sans text-body-sm text-slate">
          {mode === "live"
            ? "Paystack has not issued your live key yet. Paste it above when it arrives."
            : "Paste the test secret key from your Paystack dashboard to start testing payments."}
        </p>
      )}
    </form>
  );
}

function KeyField({
  mode,
  value,
  last4,
  legacyLast4,
  onChange,
  error,
  disabled,
}: {
  disabled: boolean;
  mode: PaystackMode;
  value: string;
  last4: string | undefined;
  legacyLast4?: string;
  onChange: (event: ChangeEvent<HTMLInputElement>) => void;
  error?: string;
}) {
  const test = mode === "test";
  const stored = last4 ?? (test ? legacyLast4 : undefined);
  return (
    <Field invalid={Boolean(error)}>
      <FieldLabel>{test ? "Test secret key" : "Live secret key"}</FieldLabel>
      <Input
        type="password"
        disabled={disabled}
        autoComplete="new-password"
        data-1p-ignore="true"
        data-lpignore="true"
        spellCheck={false}
        maxLength={512}
        value={value}
        onChange={onChange}
        placeholder={
          stored ? `•••• ${stored} — type a new key to replace` : test ? "sk_test_…" : "sk_live_…"
        }
      />
      <FieldDescription>
        {test
          ? "Starts with sk_test_. Test payments never move real money."
          : "Starts with sk_live_. Once saved, live mode takes real payments."}
        {stored ? ` A key ending ${stored} is stored; leave blank to keep it.` : ""}
      </FieldDescription>
      {error ? <FieldError match>{error}</FieldError> : null}
    </Field>
  );
}
