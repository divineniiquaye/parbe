import { type ChangeEvent, useCallback, useState } from "react";

import { Button, Field, FieldDescription, FieldError, FieldLabel, Input } from "@superhost/ui";
import { API_KEY_MAX_LENGTH } from "@superhost/validation";

import { fieldSentence } from "./field-sentence";

function focusOnMount(node: HTMLElement | null) {
  node?.focus();
}

export function SecretField({
  id,
  label,
  noun,
  last4,
  value,
  onChange,
  disabled = false,
  error,
  help,
  placeholder = "Paste the key",
  maxLength = API_KEY_MAX_LENGTH,
}: {
  id: string;
  label: string;
  noun: string;
  last4: string | undefined;
  value: string;
  onChange: (value: string) => void;
  disabled?: boolean;
  error?: string;
  help?: string;
  placeholder?: string;
  maxLength?: number;
}) {
  const [replacing, setReplacing] = useState(false);
  const stored = Boolean(last4);
  const editing = !stored || replacing;
  const onInput = useCallback(
    (event: ChangeEvent<HTMLInputElement>) => onChange(event.target.value),
    [onChange],
  );
  const onReplace = useCallback(() => setReplacing(true), []);
  const onKeep = useCallback(() => {
    setReplacing(false);
    onChange("");
  }, [onChange]);
  return (
    <Field invalid={Boolean(error)}>
      <FieldLabel htmlFor={id}>{label}</FieldLabel>
      <div className="flex flex-wrap gap-3">
        <Input
          id={id}
          ref={replacing ? focusOnMount : undefined}
          // Only the entry input carries a value; a stored key never reaches the page.
          value={editing ? value : ""}
          onChange={onInput}
          type="password"
          readOnly={!editing}
          disabled={disabled}
          maxLength={maxLength}
          placeholder={editing ? placeholder : `•••• ${last4}`}
          // "new-password" and the ignore hints stop a saved sign-in password being filled in here.
          autoComplete="new-password"
          data-1p-ignore="true"
          data-lpignore="true"
          spellCheck={false}
          className="min-w-0 flex-1"
        />
        {stored && !disabled ? (
          <Button variant="ghost" size="sm" onClick={replacing ? onKeep : onReplace}>
            {replacing ? "Keep current" : "Replace"}
          </Button>
        ) : null}
      </div>
      <FieldDescription>{secretHint(noun, last4, replacing, help)}</FieldDescription>
      {error ? <FieldError match>{fieldSentence(label, error)}</FieldError> : null}
    </Field>
  );
}

function secretHint(
  noun: string,
  last4: string | undefined,
  replacing: boolean,
  help?: string,
): string {
  const sentence = (() => {
    if (!last4) return "Stored encrypted. It is never shown again.";
    const cap = noun.charAt(0).toUpperCase() + noun.slice(1);
    if (replacing) return `Saving replaces the ${noun} ending ${last4}.`;
    return `${cap} ending ${last4} is stored. It is never shown again.`;
  })();
  return help ? `${help} ${sentence}` : sentence;
}
