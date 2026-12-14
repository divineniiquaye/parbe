"use client";

import { Combobox as BaseCombobox } from "@base-ui/react/combobox";
import { Field as BaseField } from "@base-ui/react/field";
import type { CountryCode } from "libphonenumber-js/min";
import { ChevronDown } from "lucide-react";
import {
  type ChangeEvent,
  type ClipboardEvent,
  type KeyboardEvent,
  useCallback,
  useMemo,
  useState,
} from "react";

import { Field, FieldError, FieldLabel } from "./field";
import { Input } from "./input";
import { POPUP_LAYER } from "./layers";
import {
  type CountryItem,
  countryItems,
  countryName,
  deleteBeforeSpace,
  evaluatePhone,
  filterCountryItems,
  formatAsYouType,
  pastedPhone,
  phoneFromValue,
  type PhoneRules,
} from "./phone-input-model";

export interface PhoneInputChange {
  readonly e164: string | null;
  readonly country: CountryCode;
  readonly valid: boolean;
}

export interface PhoneInputProps {
  readonly name: string;
  readonly label: string;
  readonly defaultValue?: string | null;
  readonly defaultCountry?: CountryCode;
  readonly onChange?: (value: PhoneInputChange) => void;
  readonly required?: boolean;
  readonly disabled?: boolean;
  readonly allowedPrefixes?: readonly string[];
  readonly countryRuleMessage?: string;
  readonly error?: string | null;
  readonly describedBy?: string;
  readonly id?: string;
}

function isSameCountry(a: CountryItem, b: CountryItem): boolean {
  return a.iso === b.iso;
}

function countryLabel(item: CountryItem): string {
  return item.name;
}

function renderCountry(item: CountryItem) {
  return (
    <BaseCombobox.Item
      key={item.iso}
      value={item}
      className="flex min-h-11 cursor-pointer select-none items-center gap-3 rounded-btn-sm px-3 font-sans text-body text-ink data-highlighted:bg-mist data-disabled:cursor-not-allowed data-disabled:opacity-50"
    >
      <span className="min-w-0 flex-1 truncate">{item.name}</span>
      <span className="shrink-0 font-mono text-body-sm text-slate">
        {item.iso} {item.dial}
      </span>
    </BaseCombobox.Item>
  );
}

export function PhoneInput({
  name,
  label,
  defaultValue,
  defaultCountry = "GH",
  onChange,
  required = false,
  disabled = false,
  allowedPrefixes,
  countryRuleMessage,
  error,
  describedBy,
  id,
}: PhoneInputProps) {
  const [start] = useState(() => phoneFromValue(defaultValue, defaultCountry));
  const [country, setCountry] = useState<CountryCode>(start.country);
  const [text, setText] = useState(start.text);
  const [blurred, setBlurred] = useState(false);
  const [query, setQuery] = useState("");

  const rules = useMemo<PhoneRules>(
    () => ({ required, allowedPrefixes, countryRuleMessage }),
    [required, allowedPrefixes, countryRuleMessage],
  );
  const items = useMemo(() => countryItems(allowedPrefixes), [allowedPrefixes]);
  const visible = useMemo(() => filterCountryItems(items, query), [items, query]);
  const selected = countryItems().find((item) => item.iso === country) ?? null;

  const result = evaluatePhone(text, country, rules);
  const message = error || (blurred ? result.message : null);
  const invalid = Boolean(message);

  const emit = useCallback(
    (nextText: string, nextCountry: CountryCode) => {
      setText(nextText);
      setCountry(nextCountry);
      const next = evaluatePhone(nextText, nextCountry, rules);
      onChange?.({ e164: next.e164, country: next.country, valid: next.valid });
    },
    [rules, onChange],
  );

  const applyPaste = useCallback(
    (pasted: string) => {
      setBlurred(false);
      const next = pastedPhone(pasted, country);
      emit(next.text, next.country);
    },
    [country, emit],
  );

  const onTextChange = useCallback(
    (event: ChangeEvent<HTMLInputElement>) => {
      const raw = event.target.value;
      // More than one new character at once is an autofill or a drop, so read it as a paste.
      if (raw.length - text.length > 1) {
        applyPaste(raw);
        return;
      }
      setBlurred(false);
      emit(formatAsYouType(raw, country), country);
    },
    [text, country, applyPaste, emit],
  );

  const onPaste = useCallback(
    (event: ClipboardEvent<HTMLInputElement>) => {
      event.preventDefault();
      applyPaste(event.clipboardData.getData("text"));
    },
    [applyPaste],
  );

  const onKeyDown = useCallback(
    (event: KeyboardEvent<HTMLInputElement>) => {
      if (event.key !== "Backspace") return;
      const next = deleteBeforeSpace(text);
      if (next === null) return;
      event.preventDefault();
      setBlurred(false);
      emit(formatAsYouType(next, country), country);
    },
    [text, country, emit],
  );

  const onCountryChange = useCallback(
    (item: CountryItem | null) => {
      if (!item) return;
      emit(formatAsYouType(text, item.iso), item.iso);
    },
    [text, emit],
  );

  const onOpenChange = useCallback((open: boolean) => {
    if (open) setQuery("");
  }, []);

  const onBlur = useCallback(() => setBlurred(true), []);

  return (
    <Field invalid={invalid}>
      <FieldLabel>{label}</FieldLabel>
      <div className="flex w-full min-w-0 items-stretch">
        {/* Its own field, so the country button is not labelled by the phone field's label. */}
        <BaseField.Root className="contents">
          <BaseField.Label className="sr-only">
            {`Country: ${selected ? selected.name : countryName(country)}${selected?.dial ? ` ${selected.dial}` : ""}`}
          </BaseField.Label>
          <BaseCombobox.Root
            items={visible}
            value={selected}
            onValueChange={onCountryChange}
            inputValue={query}
            onInputValueChange={setQuery}
            onOpenChange={onOpenChange}
            filter={null}
            isItemEqualToValue={isSameCountry}
            itemToStringLabel={countryLabel}
            disabled={disabled}
          >
            <BaseCombobox.Trigger className="inline-flex h-11 shrink-0 items-center justify-between gap-1 rounded-l-btn-sm border-[1.5px] border-r-0 border-taupe bg-mist px-2.5 text-ink hover:bg-paper focus-visible:z-10 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-clay min-[360px]:w-[116px] disabled:cursor-not-allowed disabled:opacity-50 motion-reduce:transition-none">
              <span className="font-mono text-body-sm">
                <span className="hidden min-[360px]:inline">{country} </span>
                {selected?.dial ?? ""}
              </span>
              <ChevronDown
                aria-hidden="true"
                size={16}
                strokeWidth={1.5}
                className="shrink-0 text-taupe"
              />
            </BaseCombobox.Trigger>
            <BaseCombobox.Portal>
              <BaseCombobox.Positioner className={POPUP_LAYER} sideOffset={6}>
                <BaseCombobox.Popup className="w-[min(20rem,calc(100vw-2rem))] overflow-hidden rounded-card-sm border border-mortar bg-paper p-2 text-ink outline-none">
                  <BaseCombobox.Input
                    aria-label="Search countries"
                    placeholder="Search countries"
                    autoComplete="off"
                    className="mb-2 h-11 w-full min-w-0 rounded-btn-sm border-[1.5px] border-taupe bg-mist px-3 font-sans text-body text-ink placeholder:text-slate outline-none focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-clay"
                  />
                  <BaseCombobox.Empty className="px-3 py-3 font-sans text-body-sm text-slate">
                    No countries match
                  </BaseCombobox.Empty>
                  <BaseCombobox.List className="max-h-[min(20rem,var(--available-height))] overflow-y-auto outline-none">
                    {renderCountry}
                  </BaseCombobox.List>
                </BaseCombobox.Popup>
              </BaseCombobox.Positioner>
            </BaseCombobox.Portal>
          </BaseCombobox.Root>
        </BaseField.Root>
        <Input
          id={id}
          type="tel"
          inputMode="tel"
          autoComplete="tel-national"
          value={text}
          onChange={onTextChange}
          onBlur={onBlur}
          onPaste={onPaste}
          onKeyDown={onKeyDown}
          aria-required={required || undefined}
          aria-describedby={describedBy}
          disabled={disabled}
          className="h-11 min-w-0 flex-1 rounded-l-none rounded-r-btn-sm"
        />
      </div>
      <input type="hidden" name={name} value={result.e164 ?? ""} />
      {message ? <FieldError match>{message}</FieldError> : null}
    </Field>
  );
}
