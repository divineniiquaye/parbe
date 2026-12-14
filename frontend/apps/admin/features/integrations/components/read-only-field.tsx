import { Field, FieldDescription, FieldLabel, Input } from "@superhost/ui";

import { CopyButton } from "./copy-button";

export function ReadOnlyField({
  id,
  label,
  value,
  hint,
}: {
  id: string;
  label: string;
  value: string;
  hint?: string;
}) {
  return (
    <Field>
      <FieldLabel htmlFor={id}>{label}</FieldLabel>
      <div className="flex flex-wrap items-center gap-3">
        <Input
          id={id}
          readOnly
          value={value}
          className="min-w-0 flex-1 font-mono"
          spellCheck={false}
        />
        <CopyButton text={value} />
      </div>
      {hint ? <FieldDescription>{hint}</FieldDescription> : null}
    </Field>
  );
}
