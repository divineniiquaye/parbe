"use client";

import { type ChangeEvent, useCallback, useState } from "react";

import {
  Checkbox,
  Field,
  FieldDescription,
  FieldLabel,
  Input,
  MonoLabel,
  SectionHeading,
} from "@superhost/ui";
import { MAX_SELECTED_EXPERIENCES, type PublicExperience } from "@superhost/validation";

import { money } from "../../../lib/format";
import {
  bookingExperiencePrice,
  fixedExperienceTotal,
  hasPriceOnRequest,
} from "../../experiences/index.ts";
import {
  type SelectedExperience,
  selectedExperienceIds,
  setExperienceNote,
  toggleExperience,
} from "../experiences";

/*
 * The Experiences step of the booking form (design-tokens.md §6; api.md §31.3). Only the active
 * experiences whose currency matches the stay are passed in; each is a checkbox with its title, one
 * slate line, its price and an optional 500-character note once ticked. At most eight may be ticked,
 * fixed prices join the running request total, and a stay with none hides the whole section.
 */

export interface BookingExperiencesProps {
  experiences: PublicExperience[];
  currency: string;
  stayTotalMinor: number;
  error?: string;
}

function ExperienceOption({
  experience,
  checked,
  disabled,
  note,
  onToggle,
  onNote,
}: {
  experience: PublicExperience;
  checked: boolean;
  disabled: boolean;
  note: string;
  onToggle: (experienceId: string) => void;
  onNote: (experienceId: string, note: string) => void;
}) {
  const titleId = `experience-title-${experience.id}`;
  const noteId = `experience-note-${experience.id}`;

  const onCheckedChange = useCallback(() => {
    onToggle(experience.id);
  }, [experience.id, onToggle]);

  const onChange = useCallback(
    (event: ChangeEvent<HTMLInputElement>) => {
      onNote(experience.id, event.target.value);
    },
    [experience.id, onNote],
  );

  return (
    <li className="flex flex-col gap-2">
      <div className="flex items-start gap-3">
        <Checkbox
          checked={checked}
          disabled={disabled}
          name="experienceIds"
          value={experience.id}
          aria-labelledby={titleId}
          onCheckedChange={onCheckedChange}
        />
        <div className="flex min-w-0 flex-1 flex-col gap-1">
          <span id={titleId} className="font-sans text-body font-medium leading-[1.3] text-ink">
            {experience.title}
          </span>
          <span className="font-sans text-body-sm text-slate">{experience.summary}</span>
          <span className="font-mono text-body-sm text-ink">
            {bookingExperiencePrice(experience)}
          </span>
        </div>
      </div>

      {checked ? (
        <Field className="pl-9">
          <FieldLabel htmlFor={noteId}>Note (optional)</FieldLabel>
          <Input
            id={noteId}
            name={`experienceNote.${experience.id}`}
            maxLength={500}
            value={note}
            onChange={onChange}
            placeholder="Anything we should know"
          />
          <FieldDescription>Up to 500 characters.</FieldDescription>
        </Field>
      ) : null}
    </li>
  );
}

export function BookingExperiences({
  experiences,
  currency,
  stayTotalMinor,
  error,
}: BookingExperiencesProps) {
  const [selection, setSelection] = useState<SelectedExperience[]>([]);

  const toggle = useCallback((experienceId: string) => {
    setSelection((current) => toggleExperience(current, experienceId));
  }, []);

  const setNote = useCallback((experienceId: string, note: string) => {
    setSelection((current) => setExperienceNote(current, experienceId, note));
  }, []);

  if (experiences.length === 0) return null;

  const ids = selectedExperienceIds(selection);
  const fixedTotal = fixedExperienceTotal(experiences, ids);
  const total = stayTotalMinor + fixedTotal;
  const atLimit = selection.length >= MAX_SELECTED_EXPERIENCES;

  return (
    <section
      aria-labelledby="booking-experiences"
      className="flex flex-col gap-4 border-t border-mortar pt-5"
    >
      <div className="flex flex-wrap items-baseline justify-between gap-2">
        <SectionHeading as="h3" id="booking-experiences" className="text-subheading">
          Experiences
        </SectionHeading>
        <MonoLabel>
          {selection.length} of {MAX_SELECTED_EXPERIENCES} selected
        </MonoLabel>
      </div>

      <ul className="m-0 flex list-none flex-col gap-4 p-0">
        {experiences.map((experience) => {
          const checked = ids.includes(experience.id);
          return (
            <ExperienceOption
              key={experience.id}
              experience={experience}
              checked={checked}
              disabled={!checked && atLimit}
              note={selection.find((item) => item.experienceId === experience.id)?.note ?? ""}
              onToggle={toggle}
              onNote={setNote}
            />
          );
        })}
      </ul>

      {atLimit ? (
        <p className="m-0 font-sans text-body-sm text-slate" aria-live="polite">
          You can choose up to {MAX_SELECTED_EXPERIENCES} experiences.
        </p>
      ) : null}

      <dl className="m-0 flex flex-col gap-2 border-t border-mortar pt-4">
        {fixedTotal > 0 ? (
          <div className="flex items-baseline justify-between gap-3">
            <dt className="m-0 font-sans text-body-sm text-slate">Experiences</dt>
            <dd className="m-0 font-mono text-body-sm text-ink">{money(fixedTotal, currency)}</dd>
          </div>
        ) : null}
        <div className="flex items-baseline justify-between gap-3">
          <dt className="m-0 font-sans text-body font-medium text-ink">Request total</dt>
          <dd className="m-0 font-mono text-body text-ink" aria-live="polite">
            {money(total, currency)}
          </dd>
        </div>
      </dl>

      {hasPriceOnRequest(experiences) ? (
        <p className="m-0 font-sans text-body-sm text-slate">
          Prices marked on request are confirmed after we accept your request.
        </p>
      ) : null}

      {error ? (
        <p className="m-0 font-sans text-body-sm text-danger" aria-live="polite">
          {error}
        </p>
      ) : null}
    </section>
  );
}
