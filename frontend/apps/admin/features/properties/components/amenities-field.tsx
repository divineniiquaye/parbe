"use client";

import { ChevronDown, Search, X } from "lucide-react";
import { type ChangeEvent, type MouseEvent, useCallback, useMemo, useState } from "react";
import { type Control, useController } from "react-hook-form";

import {
  buttonClass,
  Checkbox,
  cn,
  Field,
  FieldDescription,
  FieldError,
  FieldLabel,
  Input,
  MonoLabel,
  Popover,
  PopoverContent,
  PopoverTrigger,
  Tag,
} from "@superhost/ui";
import {
  amenitiesByGroup,
  type AmenityGroup,
  amenityLabel,
  type AmenityOption,
} from "@superhost/validation";

import type { PropertyFormValues } from "../form";

const GROUPS = amenitiesByGroup();

export function AmenitiesField({ control }: { control: Control<PropertyFormValues> }) {
  const { field, fieldState } = useController({ control, name: "amenities" });
  return (
    <AmenityPicker
      value={field.value}
      onChange={field.onChange}
      onBlur={field.onBlur}
      error={fieldState.error?.message}
    />
  );
}

function AmenityPicker({
  value,
  onChange,
  onBlur,
  error,
}: {
  value: string[];
  onChange: (next: string[]) => void;
  onBlur: () => void;
  error?: string;
}) {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const selected = useMemo(() => new Set(value), [value]);

  const toggle = useCallback(
    (tag: string, checked: boolean) => {
      if (checked) {
        if (value.includes(tag)) return;
        onChange([...value, tag]);
      } else {
        onChange(value.filter((item) => item !== tag));
      }
    },
    [onChange, value],
  );

  const remove = useCallback(
    (tag: string) => onChange(value.filter((item) => item !== tag)),
    [onChange, value],
  );

  const onQueryChange = useCallback((event: ChangeEvent<HTMLInputElement>) => {
    setQuery(event.target.value);
  }, []);

  const close = useCallback(() => setOpen(false), []);

  const onOpenChange = useCallback(
    (next: boolean) => {
      setOpen(next);
      if (!next) {
        setQuery("");
        onBlur();
      }
    },
    [onBlur],
  );

  const needle = query.trim().toLowerCase();
  const groups = useMemo(() => {
    if (needle.length === 0) return GROUPS;
    return GROUPS.map((section) => ({
      group: section.group,
      items: section.items.filter((item) => matches(item, needle)),
    })).filter((section) => section.items.length > 0);
  }, [needle]);

  return (
    <Field invalid={Boolean(error)}>
      <div className="flex items-baseline justify-between gap-3">
        <FieldLabel id="amenities-label">Amenities</FieldLabel>
        <MonoLabel>{value.length} selected</MonoLabel>
      </div>

      {value.length > 0 ? (
        <ul className="m-0 flex list-none flex-wrap gap-2 p-0">
          {value.map((tag) => (
            <li key={tag}>
              <Tag className="gap-1 pr-1.5 normal-case tracking-normal">
                {amenityLabel(tag)}
                <RemoveAmenity tag={tag} onRemove={remove} />
              </Tag>
            </li>
          ))}
        </ul>
      ) : null}

      <Popover open={open} onOpenChange={onOpenChange}>
        <PopoverTrigger
          aria-labelledby="amenities-label"
          className={buttonClass({
            variant: "ghost",
            size: "md",
            className: "w-full justify-between text-left",
          })}
        >
          <span className={cn("truncate", value.length === 0 && "font-normal text-slate")}>
            {value.length === 0
              ? "Choose amenities"
              : `${value.length} ${value.length === 1 ? "amenity" : "amenities"} selected`}
          </span>
          <ChevronDown aria-hidden="true" size={18} strokeWidth={1.5} className="shrink-0" />
        </PopoverTrigger>
        <PopoverContent align="start" className="w-[min(26rem,calc(100vw-2rem))] p-0">
          <div className="border-b border-mortar p-3">
            <div className="relative">
              <Search
                aria-hidden="true"
                size={18}
                strokeWidth={1.5}
                className="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-slate"
              />
              <Input
                autoComplete="off"
                aria-label="Search amenities"
                placeholder="Search amenities"
                value={query}
                onChange={onQueryChange}
                className="pl-10"
              />
            </div>
          </div>
          <div className="max-h-[min(14rem,var(--available-height))] overflow-y-auto p-2 sm:max-h-[min(22rem,var(--available-height))]">
            {groups.length === 0 ? (
              <p className="m-0 px-3 py-4 font-sans text-body-sm text-slate">No matches.</p>
            ) : (
              groups.map((section) => (
                <AmenityGroupSection
                  key={section.group}
                  group={section.group}
                  items={section.items}
                  selected={selected}
                  onToggle={toggle}
                />
              ))
            )}
          </div>
          <div className="flex items-center justify-between gap-3 border-t border-mortar p-3">
            <MonoLabel>{value.length} selected</MonoLabel>
            <button
              type="button"
              onClick={close}
              className={buttonClass({ variant: "ghost", size: "sm" })}
            >
              Done
            </button>
          </div>
        </PopoverContent>
      </Popover>

      <FieldDescription>
        Pick every amenity the property really has. Start typing to find one; selected amenities
        show above.
      </FieldDescription>
      {error ? <FieldError match>{error}</FieldError> : null}
    </Field>
  );
}

function AmenityGroupSection({
  group,
  items,
  selected,
  onToggle,
}: {
  group: AmenityGroup;
  items: AmenityOption[];
  selected: Set<string>;
  onToggle: (tag: string, checked: boolean) => void;
}) {
  return (
    <div className="flex flex-col gap-1 py-1">
      <h3 className="m-0 px-2 pt-2 pb-1 font-mono text-caption uppercase text-slate">{group}</h3>
      {items.map((item) => (
        <AmenityOptionRow
          key={item.value}
          item={item}
          checked={selected.has(item.value)}
          onToggle={onToggle}
        />
      ))}
    </div>
  );
}

function matches(item: AmenityOption, needle: string): boolean {
  return (
    item.label.toLowerCase().includes(needle) ||
    item.value.includes(needle) ||
    item.group.toLowerCase().includes(needle)
  );
}

function RemoveAmenity({ tag, onRemove }: { tag: string; onRemove: (tag: string) => void }) {
  const remove = useCallback(
    (event: MouseEvent<HTMLButtonElement>) => {
      event.preventDefault();
      onRemove(tag);
    },
    [onRemove, tag],
  );
  return (
    <button
      type="button"
      aria-label={`Remove ${amenityLabel(tag)}`}
      onClick={remove}
      className="relative inline-flex size-6 cursor-pointer items-center justify-center rounded-full text-ink hover:bg-taupe focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-clay before:absolute before:-inset-2.5 before:content-['']"
    >
      <X aria-hidden="true" size={14} strokeWidth={2} />
    </button>
  );
}

function AmenityOptionRow({
  item,
  checked,
  onToggle,
}: {
  item: AmenityOption;
  checked: boolean;
  onToggle: (tag: string, checked: boolean) => void;
}) {
  const onChange = useCallback(
    (next: boolean) => onToggle(item.value, next),
    [item.value, onToggle],
  );
  return (
    <label className="flex min-h-11 cursor-pointer items-center gap-3 rounded-btn-sm px-2 hover:bg-mist">
      <Checkbox checked={checked} onCheckedChange={onChange} />
      <span className="min-w-0 flex-1 font-sans text-body text-ink">{item.label}</span>
    </label>
  );
}
