"use client";

import { zodResolver } from "@hookform/resolvers/zod";
import {
  type ReactNode,
  startTransition,
  useActionState,
  useCallback,
  useEffect,
  useMemo,
} from "react";
import { useForm, useWatch } from "react-hook-form";

import type { ActionResult } from "@/lib/action-result";
import {
  Button,
  Card,
  Combobox,
  ComboboxContent,
  ComboboxInput,
  ComboboxItem,
  Field,
  FieldDescription,
  FieldError,
  FieldLabel,
  Input,
  SectionHeading,
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
  Switch,
  toastManager,
} from "@superhost/ui";
import {
  type NotificationSettings,
  notificationSettingsInput,
  type RouteName,
  type RouteStatus,
  routeValues,
} from "@superhost/validation";

import { saveRoutingAction } from "../actions";
import { problemSentences, ROUTE_LABEL } from "../overview";
import {
  countryLabel,
  countryOptions,
  fallbackText,
  forcedOff,
  internationalCodeHelp,
  internationalCodesAllowed,
  isSwitchableRoute,
  oneSignalCountryList,
  providerText,
  type RoutingValues,
  settingsToValues,
  type SwitchPath,
} from "../routing";
import { EffectivePill } from "./notification-pills";

type SwitchableRoute = "email" | "ghana_sms";
type ProviderField = "emailProvider" | "ghanaSmsProvider";

const PROVIDER_FIELD: Record<SwitchableRoute, ProviderField> = {
  email: "emailProvider",
  ghana_sms: "ghanaSmsProvider",
};
const PROVIDER_ITEMS: Record<SwitchableRoute, { value: string; label: string }[]> = {
  email: [
    { value: "plunk", label: "Plunk" },
    { value: "onesignal", label: "OneSignal" },
  ],
  ghana_sms: [
    { value: "appstract_sms", label: "AppStract" },
    { value: "onesignal", label: "OneSignal" },
  ],
};
const PROVIDER_CAPTION: Record<SwitchableRoute, string> = {
  email: "Email provider",
  ghana_sms: "SMS provider in Ghana",
};

const FIELD_HELP = {
  fallback:
    "Only when the first provider clearly refused the message. Never after a timeout, and never for someone who replied STOP.",
  international: "Sent through OneSignal. RCS first when your sender supports it, then SMS.",
  dailyCap: "Messages to numbers outside Ghana stop for the day at this number.",
  otp: "Off: codes use Plunk and AppStract only.",
  codes:
    "Lets people outside Ghana sign in with a text message. Fraudsters target this to run up SMS costs; keep it off unless you need it.",
  push: "Lets guests and staff turn on notifications in their browser.",
} as const;

const DAILY_CAP_PATH = "internationalSms.dailyCap";
const COUNTRIES_PATH = "internationalSms.countryPrefixes";
const CODES_PATH = "otp.internationalEnabled";

const TH_CLASS = "py-3 pr-3 text-left font-mono text-caption font-normal uppercase text-slate";

function messageAt(errors: unknown, path: string): string | undefined {
  let node: unknown = errors;
  for (const key of path.split(".")) {
    if (typeof node !== "object" || node === null) return undefined;
    node = (node as Record<string, unknown>)[key];
  }
  const message = (node as { message?: unknown } | undefined)?.message;
  return typeof message === "string" ? message : undefined;
}

export function RoutingForm({
  settings,
  owner,
}: {
  settings: NotificationSettings;
  owner: boolean;
}) {
  const baseline = useMemo(() => settingsToValues(settings), [settings]);
  const [state, formAction, pending] = useActionState<
    ActionResult<NotificationSettings> | null,
    FormData
  >(saveRoutingAction, null);
  const {
    control,
    handleSubmit,
    register,
    reset,
    setValue,
    formState: { errors, isDirty },
  } = useForm<RoutingValues>({
    resolver: zodResolver(notificationSettingsInput),
    defaultValues: baseline,
    mode: "onTouched",
  });
  const values = useWatch({ control, defaultValue: baseline }) as RoutingValues;

  // A saved form becomes the new baseline: the page has the stored settings now.
  useEffect(() => {
    if (state?.ok) {
      reset(settingsToValues(state.data));
      toastManager.add({ title: "Routing saved.", type: "success" });
    }
  }, [state, reset]);

  const submit = useCallback(
    (parsed: RoutingValues) => {
      const data = new FormData();
      data.set("payload", JSON.stringify(parsed));
      startTransition(() => formAction(data));
    },
    [formAction],
  );

  // Switching text messages to other countries, or the codes through OneSignal, off also switches the international
  // code switch off, so the form never holds a combination the API refuses (routing.ts `forcedOff`).
  const setSwitch = useCallback(
    (path: SwitchPath, next: boolean) => {
      setValue(path, next as never, { shouldDirty: true });
      const forced = forcedOff(path, next);
      if (forced) setValue(forced, false, { shouldDirty: true });
    },
    [setValue],
  );

  const setProvider = useCallback(
    (route: SwitchableRoute, next: string) => {
      setValue(PROVIDER_FIELD[route], next as never, { shouldDirty: true });
    },
    [setValue],
  );

  const setCountries = useCallback(
    (next: unknown) => {
      const codes = Array.isArray(next)
        ? next.filter((item): item is string => typeof item === "string")
        : [];
      setValue(COUNTRIES_PATH, codes, { shouldDirty: true, shouldValidate: true });
    },
    [setValue],
  );
  const resetCountries = useCallback(() => setCountries(oneSignalCountryList()), [setCountries]);
  const discard = useCallback(() => reset(baseline), [baseline, reset]);

  const serverFields = state && !state.ok ? (state.fields ?? {}) : {};
  const serverError = state && !state.ok && !state.fields ? state.error : null;
  const fieldMessage = (path: string) => messageAt(errors, path) ?? serverFields[path];
  const hasErrors = Object.keys(errors).length > 0 || Object.keys(serverFields).length > 0;
  const statusByRoute = new Map<RouteName, RouteStatus>(
    settings.routes.map((route) => [route.route, route]),
  );
  const controlsOff = !owner || pending;
  const codesHelp = internationalCodeHelp(values);

  return (
    <form noValidate onSubmit={handleSubmit(submit)} className="flex min-w-0 flex-col gap-6">
      <Card
        as="section"
        size="sm"
        aria-labelledby="channel-routing"
        className="flex min-w-0 flex-col gap-4"
      >
        <SectionHeading
          as="h2"
          id="channel-routing"
          className="text-subheading-lg md:text-subheading-lg"
        >
          Channel routing
        </SectionHeading>
        <div className="min-w-0">
          <table
            aria-labelledby="channel-routing"
            className="w-full table-fixed border-collapse font-sans text-body-sm text-ink max-lg:block"
          >
            <thead className="max-lg:sr-only">
              <tr className="border-b border-mortar">
                <th scope="col" className={`w-[22%] ${TH_CLASS}`}>
                  Messages
                </th>
                <th scope="col" className={`w-[20%] ${TH_CLASS}`}>
                  Provider
                </th>
                <th scope="col" className={`w-[16%] ${TH_CLASS}`}>
                  If it fails
                </th>
                <th scope="col" className={`w-[14%] ${TH_CLASS}`}>
                  Now
                </th>
                <th
                  scope="col"
                  className="w-[28%] py-3 text-left font-mono text-caption font-normal uppercase text-slate"
                >
                  Notes
                </th>
              </tr>
            </thead>
            <tbody className="max-lg:block">
              {routeValues.map((route) => {
                const status = statusByRoute.get(route);
                if (!status) return null;
                return (
                  <RouteRow
                    key={route}
                    route={route}
                    status={status}
                    values={values}
                    disabled={controlsOff}
                    onProvider={setProvider}
                  />
                );
              })}
            </tbody>
          </table>
        </div>
      </Card>

      <Card
        as="section"
        size="sm"
        aria-labelledby="switches"
        className="flex min-w-0 flex-col gap-6"
      >
        <SectionHeading as="h2" id="switches" className="text-subheading-lg md:text-subheading-lg">
          Switches
        </SectionHeading>

        <SwitchRow
          path="fallbackEnabled"
          id="fallback-enabled"
          label="Try the other provider when one refuses"
          help={FIELD_HELP.fallback}
          checked={values.fallbackEnabled}
          disabled={controlsOff}
          onSwitch={setSwitch}
        />

        <SwitchRow
          path="internationalSms.enabled"
          id="international-sms"
          label="Text messages to other countries"
          help={FIELD_HELP.international}
          checked={values.internationalSms.enabled}
          disabled={controlsOff}
          onSwitch={setSwitch}
        >
          {values.internationalSms.enabled ? (
            <div className="flex min-w-0 flex-col gap-5 border-l-2 border-mortar pl-4">
              <Field invalid={Boolean(fieldMessage(DAILY_CAP_PATH))} className="max-w-48">
                <FieldLabel>Daily limit</FieldLabel>
                <Input
                  type="number"
                  inputMode="numeric"
                  min={0}
                  max={2000}
                  step={1}
                  className="font-mono"
                  disabled={controlsOff}
                  {...register(DAILY_CAP_PATH, { valueAsNumber: true })}
                />
                <FieldDescription>{FIELD_HELP.dailyCap}</FieldDescription>
                {fieldMessage(DAILY_CAP_PATH) ? (
                  <FieldError match>{fieldMessage(DAILY_CAP_PATH)}</FieldError>
                ) : null}
              </Field>

              <Field invalid={Boolean(fieldMessage(COUNTRIES_PATH))} className="min-w-0">
                <FieldLabel>Countries</FieldLabel>
                <CountryCombobox
                  codes={values.internationalSms.countryPrefixes}
                  disabled={controlsOff}
                  onChange={setCountries}
                />
                {fieldMessage(COUNTRIES_PATH) ? (
                  <FieldError match>{fieldMessage(COUNTRIES_PATH)}</FieldError>
                ) : null}
              </Field>

              <ul aria-label="Chosen countries" className="m-0 flex list-none flex-col gap-1 p-0">
                {values.internationalSms.countryPrefixes.map((code) => (
                  <ChosenCountry
                    key={code}
                    code={code}
                    disabled={controlsOff}
                    codes={values.internationalSms.countryPrefixes}
                    onChange={setCountries}
                  />
                ))}
              </ul>

              <div>
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  disabled={controlsOff}
                  onClick={resetCountries}
                >
                  Reset to OneSignal&apos;s list
                </Button>
              </div>
            </div>
          ) : null}
        </SwitchRow>

        <SwitchRow
          path="otp.viaOnesignal"
          id="otp-via-onesignal"
          label="Send sign-in codes through OneSignal"
          help={FIELD_HELP.otp}
          checked={values.otp.viaOnesignal}
          disabled={controlsOff}
          onSwitch={setSwitch}
        />

        <SwitchRow
          path={CODES_PATH}
          id="otp-international"
          label="Sign-in codes to other countries"
          help={codesHelp ? `${FIELD_HELP.codes} ${codesHelp}` : FIELD_HELP.codes}
          checked={values.otp.internationalEnabled}
          disabled={controlsOff || !internationalCodesAllowed(values)}
          onSwitch={setSwitch}
          error={fieldMessage(CODES_PATH)}
        />

        <SwitchRow
          path="pushEnabled"
          id="push-enabled"
          label="Browser push"
          help={FIELD_HELP.push}
          checked={values.pushEnabled}
          disabled={controlsOff}
          onSwitch={setSwitch}
        />
      </Card>

      {owner ? (
        <div className="sticky bottom-0 z-40 -mx-4 border-t border-mortar bg-canvas px-4 py-3 md:-mx-6 md:px-6 xl:-mx-8 xl:px-8 min-[120rem]:-mx-10 min-[120rem]:px-10">
          <div className="flex flex-wrap items-center justify-end gap-3">
            <div
              aria-live="polite"
              className={
                hasErrors || serverError
                  ? "mr-auto min-h-5 font-sans text-body-sm text-danger"
                  : "mr-auto min-h-5 font-sans text-body-sm text-slate"
              }
            >
              {serverError ?? (hasErrors ? "Check the highlighted fields." : null)}
            </div>
            <Button type="button" variant="ghost" disabled={!isDirty || pending} onClick={discard}>
              Discard
            </Button>
            <Button type="submit" disabled={!isDirty} loading={pending}>
              Save routing
            </Button>
          </div>
        </div>
      ) : null}
    </form>
  );
}

function RouteRow({
  route,
  status,
  values,
  disabled,
  onProvider,
}: {
  route: RouteName;
  status: RouteStatus;
  values: RoutingValues;
  disabled: boolean;
  onProvider: (route: SwitchableRoute, next: string) => void;
}) {
  const problems = problemSentences(status);
  return (
    <tr className="border-b border-mortar last:border-b-0 max-lg:mb-4 max-lg:flex max-lg:flex-col max-lg:rounded-card-sm max-lg:border max-lg:bg-paper max-lg:p-5">
      <th
        scope="row"
        className="py-3 pr-3 text-left align-top font-sans text-body font-medium text-ink max-lg:block max-lg:p-0"
      >
        {ROUTE_LABEL[route]}
      </th>
      <td className="py-3 pr-3 align-top max-lg:block max-lg:p-0 max-lg:pt-3">
        <CellCaption>Provider</CellCaption>
        {isSwitchableRoute(route) ? (
          <ProviderSelect
            route={route}
            value={values[PROVIDER_FIELD[route]]}
            disabled={disabled}
            onChange={onProvider}
          />
        ) : (
          <span className="font-sans text-body-sm text-ink">{providerText(route, values)}</span>
        )}
      </td>
      <td className="py-3 pr-3 align-top max-lg:block max-lg:p-0 max-lg:pt-3">
        <CellCaption>If it fails</CellCaption>
        <span className="font-sans text-body-sm text-ink">{fallbackText(status.fallback)}</span>
      </td>
      <td className="py-3 pr-3 align-top max-lg:block max-lg:p-0 max-lg:pt-3">
        <CellCaption>Now</CellCaption>
        <EffectivePill effective={status.effective} />
      </td>
      <td className="py-3 align-top max-lg:block max-lg:p-0 max-lg:pt-3">
        <CellCaption>Notes</CellCaption>
        {problems.length === 0 ? (
          <span className="font-sans text-body-sm text-slate">None</span>
        ) : (
          <ul className="m-0 flex list-none flex-col gap-1 p-0">
            {problems.map((sentence) => (
              <li key={sentence} className="font-sans text-body-sm text-slate">
                {sentence}
              </li>
            ))}
          </ul>
        )}
      </td>
    </tr>
  );
}

function CellCaption({ children }: { children: string }) {
  return (
    <span className="mb-1 block font-mono text-caption uppercase text-slate lg:hidden">
      {children}
    </span>
  );
}

function ProviderSelect({
  route,
  value,
  disabled,
  onChange,
}: {
  route: SwitchableRoute;
  value: string;
  disabled: boolean;
  onChange: (route: SwitchableRoute, next: string) => void;
}) {
  const handle = useCallback(
    (next: unknown) => {
      if (typeof next === "string") onChange(route, next);
    },
    [onChange, route],
  );
  const items = PROVIDER_ITEMS[route];
  return (
    <Select items={items} value={value} onValueChange={handle} disabled={disabled}>
      <SelectTrigger size="sm" aria-label={PROVIDER_CAPTION[route]} className="w-full">
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {items.map((item) => (
          <SelectItem key={item.value} value={item.value}>
            {item.label}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}

function CountryCombobox({
  codes,
  disabled,
  onChange,
}: {
  codes: string[];
  disabled: boolean;
  onChange: (next: unknown) => void;
}) {
  const items = useMemo(() => countryOptions().map((option) => option.code), []);
  return (
    <Combobox
      multiple
      items={items}
      value={codes}
      onValueChange={onChange}
      itemToStringLabel={countryLabel}
      disabled={disabled}
    >
      <ComboboxInput placeholder="Search by country or code" autoComplete="off" />
      <ComboboxContent emptyText="No countries match">
        {(code: string) => (
          <ComboboxItem key={code} value={code}>
            {countryLabel(code)}
          </ComboboxItem>
        )}
      </ComboboxContent>
    </Combobox>
  );
}

function ChosenCountry({
  code,
  codes,
  disabled,
  onChange,
}: {
  code: string;
  codes: string[];
  disabled: boolean;
  onChange: (next: unknown) => void;
}) {
  const remove = useCallback(
    () => onChange(codes.filter((item) => item !== code)),
    [code, codes, onChange],
  );
  const label = countryLabel(code);
  return (
    <li className="flex min-h-11 min-w-0 items-center justify-between gap-3">
      <span className="min-w-0 truncate font-sans text-body-sm text-ink">{label}</span>
      <Button
        type="button"
        variant="ghost"
        size="sm"
        aria-label={`Remove ${label}`}
        disabled={disabled}
        onClick={remove}
      >
        Remove
      </Button>
    </li>
  );
}

function SwitchRow({
  path,
  id,
  label,
  help,
  checked,
  disabled,
  onSwitch,
  error,
  children,
}: {
  path: SwitchPath;
  id: string;
  label: string;
  help: string;
  checked: boolean;
  disabled: boolean;
  onSwitch: (path: SwitchPath, next: boolean) => void;
  error?: string;
  children?: ReactNode;
}) {
  const handle = useCallback((next: boolean) => onSwitch(path, next), [onSwitch, path]);
  return (
    <div className="flex min-w-0 flex-col gap-4 border-t border-mortar pt-6 first:border-t-0 first:pt-0">
      <div className="flex min-w-0 items-start justify-between gap-4">
        <div className="flex min-w-0 flex-col gap-1">
          <span id={`${id}-label`} className="font-sans text-body font-medium text-ink">
            {label}
          </span>
          <span id={`${id}-help`} className="font-sans text-body-sm text-slate">
            {help}
          </span>
          {error ? <span className="font-sans text-body-sm text-danger">{error}</span> : null}
        </div>
        <Switch
          id={id}
          checked={checked}
          onCheckedChange={handle}
          disabled={disabled}
          aria-labelledby={`${id}-label`}
          aria-describedby={`${id}-help`}
          className="mt-1"
        />
      </div>
      {children}
    </div>
  );
}
