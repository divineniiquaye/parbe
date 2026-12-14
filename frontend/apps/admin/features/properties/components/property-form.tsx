"use client";

import { zodResolver } from "@hookform/resolvers/zod";
import { upload } from "@vercel/blob/client";
import Link from "next/link";
import { useRouter } from "next/navigation";
import {
  type ReactElement,
  startTransition,
  useActionState,
  useCallback,
  useEffect,
  useRef,
  useState,
} from "react";
import { type Control, type FieldPath, useController, useForm, useWatch } from "react-hook-form";

import type { ActionResult } from "@/lib/action-result";
import { useSelectChange } from "@/lib/select-change";
import {
  Button,
  ButtonLink,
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
  MonoLabel,
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
  Textarea,
} from "@superhost/ui";
import { spaceTypeOptions, uploadContentType, type UploadInput } from "@superhost/validation";

import { recordPropertyPhotoAction } from "../actions";
import {
  formIssue,
  propertyFormSchema,
  type PropertyFormValues,
  type SecretClears,
  TIME_ZONES,
  toPropertyBody,
} from "../form";
import { AmenitiesField } from "./amenities-field";
import { PropertyPhotoPicker } from "./property-photo-picker";

export type SaveAction = (
  previous: ActionResult<{ id: string }> | null,
  formData: FormData,
) => Promise<ActionResult<{ id: string }>>;

export function PropertyForm({
  defaultValues,
  action,
  cancelHref,
  submitLabel,
  orgId,
  enablePhotos = false,
}: {
  defaultValues: PropertyFormValues;
  action: SaveAction;
  cancelHref: string;
  submitLabel: string;
  orgId?: string;
  enablePhotos?: boolean;
}) {
  const router = useRouter();
  const [state, formAction, pending] = useActionState<
    ActionResult<{ id: string }> | null,
    FormData
  >(action, null);
  const {
    register,
    handleSubmit,
    control,
    setError,
    setValue,
    formState: { errors },
  } = useForm<PropertyFormValues>({
    resolver: zodResolver(propertyFormSchema),
    defaultValues,
    mode: "onTouched",
  });

  // Photos chosen before the property exists. The create action returns the new id first, then
  // each file goes browser → Vercel Blob and its metadata is recorded by a server action.
  const [photos, setPhotos] = useState<File[]>([]);
  const [photoProgress, setPhotoProgress] = useState<string | null>(null);
  const uploadedFor = useRef<string | null>(null);

  const kind = useWatch({ control, name: "kind" });
  const isSpace = kind === "space";
  const onKindChange = useCallback(
    (next: unknown) => {
      if (next !== "apartment" && next !== "space") return;
      setValue("kind", next, { shouldDirty: true });
      setValue("checkInTime", next === "space" ? "08:00" : "15:00", { shouldDirty: true });
      setValue("checkOutTime", next === "space" ? "20:00" : "11:00", { shouldDirty: true });
    },
    [setValue],
  );

  useEffect(() => {
    if (!state) return;
    if (!state.ok) {
      if (state.fields) {
        for (const [name, message] of Object.entries(state.fields)) {
          const field = fieldFromServer(name);
          if (field) setError(field, { message });
        }
      }
      return;
    }

    const id = state.data.id;
    if (uploadedFor.current === id) return;
    uploadedFor.current = id;
    const target = `/properties/${id}`;

    if (!enablePhotos || photos.length === 0 || !orgId) {
      router.push(target);
      return;
    }

    let active = true;
    void (async () => {
      let failed = 0;
      // Upload in reverse: the first chosen photo is recorded last, so the API's newest-image
      // cover rule makes it the cover shown in the admin list.
      for (const [index, file] of photos.toReversed().entries()) {
        if (!active) return;
        setPhotoProgress(`Uploading photo ${index + 1} of ${photos.length}…`);
        try {
          // Sequential on purpose: one file at a time keeps progress and blob writes predictable.
          // oxlint-disable-next-line no-await-in-loop
          await uploadPropertyPhoto(orgId, id, file);
        } catch {
          failed += 1;
        }
      }
      if (!active) return;
      setPhotoProgress(null);
      router.push(failed > 0 ? `${target}?photosFailed=${failed}` : target);
    })();

    return () => {
      active = false;
    };
  }, [enablePhotos, orgId, photos, router, setError, state]);

  // "Clear" on a stored secret: the field empties and the save sends null for it (review RV-04 S6).
  const [clears, setClears] = useState<SecretClears>({ wifiPassword: false, doorCode: false });
  const storedWifi = defaultValues.wifiPassword !== "";
  const storedDoor = defaultValues.doorCode !== "";

  const toggleClear = useCallback(
    (field: keyof SecretClears) => {
      const next = !clears[field];
      setClears((current) => ({ ...current, [field]: next }));
      setValue(field, next ? "" : defaultValues[field], { shouldDirty: true });
    },
    [clears, defaultValues, setValue],
  );

  const toggleWifiClear = useCallback(() => toggleClear("wifiPassword"), [toggleClear]);
  const toggleDoorClear = useCallback(() => toggleClear("doorCode"), [toggleClear]);

  function submit(values: PropertyFormValues) {
    const issue = formIssue(values);
    if (issue) {
      setError(issue.field, { message: issue.message });
      return;
    }
    const data = new FormData();
    data.set("payload", JSON.stringify(toPropertyBody(values, clears)));
    startTransition(() => formAction(data));
  }

  const serverError = state && !state.ok && !state.fields ? state.error : null;
  const hasErrors = Object.keys(errors).length > 0;

  return (
    <form noValidate onSubmit={handleSubmit(submit)} className="flex flex-col gap-6">
      <div className="grid grid-cols-1 gap-6 lg:grid-cols-2">
        <Card size="sm" className="@container flex min-w-0 flex-col gap-5">
          <MonoLabel>Basics</MonoLabel>
          <KindField control={control} onChange={onKindChange} />
          {isSpace ? <SpaceTypeField control={control} /> : null}
          <TextField label="Name" error={errors.name?.message}>
            <Input {...register("name")} />
          </TextField>
          <TextField label="Address line 1" error={errors.line1?.message}>
            <Input autoComplete="address-line1" {...register("line1")} />
          </TextField>
          <TextField label="Address line 2" error={errors.line2?.message}>
            <Input autoComplete="address-line2" {...register("line2")} />
          </TextField>
          <div className="grid grid-cols-1 gap-5 @md:grid-cols-2">
            <TextField label="City" error={errors.city?.message}>
              <Input autoComplete="address-level2" {...register("city")} />
            </TextField>
            <TextField label="Region" error={errors.region?.message}>
              <Input autoComplete="address-level1" {...register("region")} />
            </TextField>
            <TextField label="Postal code" error={errors.postalCode?.message}>
              <Input autoComplete="postal-code" {...register("postalCode")} />
            </TextField>
            <TextField
              label="Country code"
              description="Two letters, such as GH."
              error={errors.countryCode?.message}
            >
              <Input maxLength={2} autoCapitalize="characters" {...register("countryCode")} />
            </TextField>
          </div>
          <TimeZoneField control={control} />
        </Card>

        <Card size="sm" className="@container flex min-w-0 flex-col gap-5">
          <MonoLabel>{isSpace ? "Capacity and access" : "Layout and stay"}</MonoLabel>
          <div className="grid grid-cols-1 gap-5 @md:grid-cols-2">
            {isSpace ? null : (
              <>
                <TextField label="Bedrooms" error={errors.bedrooms?.message}>
                  <Input inputMode="numeric" {...register("bedrooms")} />
                </TextField>
                <TextField label="Bathrooms" error={errors.bathrooms?.message}>
                  <Input inputMode="numeric" {...register("bathrooms")} />
                </TextField>
                <TextField label="Half bathrooms" error={errors.halfBathrooms?.message}>
                  <Input inputMode="numeric" {...register("halfBathrooms")} />
                </TextField>
              </>
            )}
            <TextField
              label={isSpace ? "Capacity" : "Max guests"}
              description={isSpace ? "The most guests the space can hold." : undefined}
              error={errors.maxGuests?.message}
            >
              <Input inputMode="numeric" {...register("maxGuests")} />
            </TextField>
            <TextField
              label={isSpace ? "Access from" : "Check-in time"}
              description={isSpace ? "The space's opening time." : "24-hour, such as 15:00."}
              error={errors.checkInTime?.message}
            >
              <Input inputMode="numeric" placeholder="15:00" {...register("checkInTime")} />
            </TextField>
            <TextField
              label={isSpace ? "Access until" : "Check-out time"}
              description={isSpace ? "The space's closing time." : "24-hour, such as 11:00."}
              error={errors.checkOutTime?.message}
            >
              <Input inputMode="numeric" placeholder="11:00" {...register("checkOutTime")} />
            </TextField>
          </div>
          <AmenitiesField control={control} />
          {isSpace ? null : (
            <TextField label="Parking" error={errors.parkingInfo?.message}>
              <Textarea {...register("parkingInfo")} />
            </TextField>
          )}
          <TextField label="House rules" error={errors.houseRules?.message}>
            <Textarea {...register("houseRules")} />
          </TextField>
          <TextField label="Notes for the team" error={errors.notes?.message}>
            <Textarea {...register("notes")} />
          </TextField>
        </Card>
      </div>

      {isSpace ? null : (
        <Card tone="ink" size="sm" className="@container flex min-w-0 flex-col gap-5">
          <MonoLabel tone="inverse">Access details (optional)</MonoLabel>
          <p className="m-0 max-w-prose font-sans text-body-sm text-mortar">
            Fill these in only when the property has Wi-Fi or a smart lock; leave them blank when it
            has neither. Owners, managers and cleaners with an open task can see them. On an
            existing property, a blank field keeps the stored value; use Clear to remove one.
          </p>
          <div className="grid grid-cols-1 gap-5 @md:grid-cols-2 @xl:grid-cols-3">
            <TextField tone="ink" label="Wifi network (optional)" error={errors.wifiName?.message}>
              <Input {...register("wifiName")} />
            </TextField>
            <TextField
              tone="ink"
              label="Wifi password (optional)"
              error={errors.wifiPassword?.message}
              description={clears.wifiPassword ? "Removed when you save." : undefined}
            >
              <div className="flex flex-col items-stretch gap-2">
                <Input
                  type="password"
                  autoComplete="off"
                  {...register("wifiPassword", {
                    onChange: () => setClears((c) => ({ ...c, wifiPassword: false })),
                  })}
                />
                {storedWifi ? (
                  <SecretClearButton
                    label="wifi password"
                    cleared={clears.wifiPassword}
                    onToggle={toggleWifiClear}
                  />
                ) : null}
              </div>
            </TextField>
            <TextField
              tone="ink"
              label="Door code (optional)"
              error={errors.doorCode?.message}
              description={clears.doorCode ? "Removed when you save." : undefined}
            >
              <div className="flex flex-col items-stretch gap-2">
                <Input
                  type="password"
                  autoComplete="off"
                  inputMode="numeric"
                  {...register("doorCode", {
                    onChange: () => setClears((c) => ({ ...c, doorCode: false })),
                  })}
                />
                {storedDoor ? (
                  <SecretClearButton
                    label="door code"
                    cleared={clears.doorCode}
                    onToggle={toggleDoorClear}
                  />
                ) : null}
              </div>
            </TextField>
          </div>
        </Card>
      )}

      {enablePhotos && orgId ? (
        <Card size="sm" className="flex min-w-0 flex-col gap-4">
          <MonoLabel>Photos</MonoLabel>
          <PropertyPhotoPicker
            files={photos}
            onChange={setPhotos}
            disabled={pending || photoProgress !== null}
          />
        </Card>
      ) : null}

      <div className="sticky bottom-0 z-40 -mx-4 border-t border-mortar bg-canvas px-4 py-3 md:-mx-6 md:px-6 xl:-mx-8 xl:px-8 min-[120rem]:-mx-10 min-[120rem]:px-10">
        <div className="flex flex-wrap items-center justify-end gap-3">
          <div
            aria-live="polite"
            className={
              photoProgress === null && (serverError || hasErrors)
                ? "mr-auto min-h-5 font-sans text-body-sm text-danger"
                : "mr-auto min-h-5 font-sans text-body-sm text-slate"
            }
          >
            {photoProgress ?? serverError ?? (hasErrors ? "Check the highlighted fields." : null)}
          </div>
          <ButtonLink as={Link} href={cancelHref} variant="ghost">
            Cancel
          </ButtonLink>
          <Button type="submit" loading={pending || photoProgress !== null}>
            {submitLabel}
          </Button>
        </div>
      </div>
    </form>
  );
}

function SecretClearButton({
  label,
  cleared,
  onToggle,
}: {
  label: string;
  cleared: boolean;
  onToggle: () => void;
}) {
  return (
    <button
      type="button"
      onClick={onToggle}
      className="min-h-11 self-start font-sans text-body-sm font-medium text-paper underline underline-offset-4 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-paper"
    >
      {cleared ? `Keep the stored ${label}` : `Clear the stored ${label}`}
    </button>
  );
}

function TextField({
  label,
  description,
  error,
  children,
  tone = "paper",
}: {
  label: string;
  description?: string;
  error?: string;
  children: ReactElement;
  tone?: "paper" | "ink";
}) {
  const onInk = tone === "ink";
  return (
    <Field invalid={Boolean(error)}>
      <FieldLabel className={onInk ? "text-paper" : undefined}>{label}</FieldLabel>
      {children}
      {description ? (
        <FieldDescription className={onInk ? "text-mortar" : undefined}>
          {description}
        </FieldDescription>
      ) : null}
      {error ? <FieldError match>{error}</FieldError> : null}
    </Field>
  );
}

const MAX_IMAGE_BYTES = 15 * 1024 * 1024;

async function uploadPropertyPhoto(orgId: string, propertyId: string, file: File): Promise<void> {
  const contentType = imageContentType(file);
  if (!contentType) throw new Error("Unsupported image type.");
  if (file.size > MAX_IMAGE_BYTES) throw new Error("Image is larger than 15 MB.");

  const blob = await upload(`org/${orgId}/property/${propertyId}/${slugify(file.name)}`, file, {
    access: "public",
    handleUploadUrl: "/api/uploads",
    clientPayload: JSON.stringify({ entityType: "property", entityId: propertyId }),
    multipart: file.size > 8 * 1024 * 1024,
  });
  const recorded = await recordPropertyPhotoAction({
    entityType: "property",
    entityId: propertyId,
    url: blob.url,
    pathname: blob.pathname,
    contentType,
    sizeBytes: file.size,
    originalName: file.name.slice(0, 255),
  });
  if (!recorded.ok) throw new Error(recorded.error);
}

function imageContentType(file: File): UploadInput["contentType"] | null {
  const raw = file.type || (/\.(heic|heif)$/i.test(file.name) ? "image/heic" : "");
  const parsed = uploadContentType.safeParse(raw);
  return parsed.success ? parsed.data : null;
}

function slugify(name: string): string {
  const slug = name
    .toLowerCase()
    .replace(/[^a-z0-9.]+/g, "-")
    .replace(/\.{2,}/g, ".")
    .replace(/^[-.]+|-+$/g, "")
    .slice(0, 120);
  return slug || "photo";
}

function fieldFromServer(name: string): FieldPath<PropertyFormValues> | null {
  const map: Record<string, FieldPath<PropertyFormValues>> = {
    kind: "kind",
    spaceType: "spaceType",
    name: "name",
    "address.line1": "line1",
    "address.line2": "line2",
    "address.city": "city",
    "address.region": "region",
    "address.postalCode": "postalCode",
    "address.countryCode": "countryCode",
    timezone: "timezone",
    bedrooms: "bedrooms",
    bathrooms: "bathrooms",
    halfBathrooms: "halfBathrooms",
    maxGuests: "maxGuests",
    checkInTime: "checkInTime",
    checkOutTime: "checkOutTime",
    wifiName: "wifiName",
    wifiPassword: "wifiPassword",
    doorCode: "doorCode",
    parkingInfo: "parkingInfo",
    houseRules: "houseRules",
    amenities: "amenities",
    notes: "notes",
  };
  return map[name] ?? null;
}

function TimeZoneField({ control }: { control: Control<PropertyFormValues> }) {
  const { field, fieldState } = useController({ control, name: "timezone" });
  const onValueChange = useSelectChange(field.onChange);
  return (
    <Field invalid={Boolean(fieldState.error)}>
      <FieldLabel>Time zone</FieldLabel>
      <Combobox items={TIME_ZONES} value={field.value} onValueChange={onValueChange}>
        <ComboboxInput onBlur={field.onBlur} placeholder="Search time zones" autoComplete="off" />
        <ComboboxContent>
          {(zone: string) => (
            <ComboboxItem key={zone} value={zone}>
              {zone}
            </ComboboxItem>
          )}
        </ComboboxContent>
      </Combobox>
      <FieldDescription>Check-in and check-out times are read in this zone.</FieldDescription>
      {fieldState.error ? <FieldError match>{fieldState.error.message}</FieldError> : null}
    </Field>
  );
}

const KIND_ITEMS = { apartment: "Apartment", space: "Space or venue" };

function KindField({
  control,
  onChange,
}: {
  control: Control<PropertyFormValues>;
  onChange: (value: unknown) => void;
}) {
  const { field, fieldState } = useController({ control, name: "kind" });
  return (
    <Field invalid={Boolean(fieldState.error)}>
      <FieldLabel>Type</FieldLabel>
      <Select items={KIND_ITEMS} value={field.value} onValueChange={onChange}>
        <SelectTrigger>
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <SelectItem value="apartment">Apartment</SelectItem>
          <SelectItem value="space">Space or venue</SelectItem>
        </SelectContent>
      </Select>
      <FieldDescription>
        Apartments are booked by the night. Spaces such as a pool or event venue are booked by the
        day.
      </FieldDescription>
      {fieldState.error ? <FieldError match>{fieldState.error.message}</FieldError> : null}
    </Field>
  );
}

const SPACE_TYPE_ITEMS = Object.fromEntries(
  spaceTypeOptions.map((option) => [option.value, option.label]),
);

function SpaceTypeField({ control }: { control: Control<PropertyFormValues> }) {
  const { field, fieldState } = useController({ control, name: "spaceType" });
  const onValueChange = useSelectChange(field.onChange);
  return (
    <Field invalid={Boolean(fieldState.error)}>
      <FieldLabel>Space type</FieldLabel>
      <Select items={SPACE_TYPE_ITEMS} value={field.value} onValueChange={onValueChange}>
        <SelectTrigger>
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {spaceTypeOptions.map((option) => (
            <SelectItem key={option.value} value={option.value}>
              {option.label}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
      <FieldDescription>
        Used on the space page and in search results, for example Pool or Event space.
      </FieldDescription>
      {fieldState.error ? <FieldError match>{fieldState.error.message}</FieldError> : null}
    </Field>
  );
}
