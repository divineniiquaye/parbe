"use client";

import { zodResolver } from "@hookform/resolvers/zod";
import { useRouter } from "next/navigation";
import { startTransition, useActionState, useState } from "react";
import { type Control, useController, useForm, useWatch } from "react-hook-form";

import type { ActionResult } from "@/lib/action-result";
import { useSelectChange } from "@/lib/select-change";
import {
  Button,
  buttonClass,
  Dialog,
  DialogContent,
  DialogDescription,
  DialogTitle,
  DialogTrigger,
  Field,
  FieldDescription,
  FieldError,
  FieldLabel,
  Input,
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
  toastManager,
} from "@superhost/ui";
import { channelValues, type Listing, listingStatusValues } from "@superhost/validation";

import {
  emptyListingValues,
  hasChannelLinks,
  listingFormSchema,
  type ListingFormValues,
  listingToValues,
  toListingBody,
} from "../form";

type SaveAction = (
  previous: ActionResult<{ id: string }> | null,
  formData: FormData,
) => Promise<ActionResult<{ id: string }>>;

const CHANNEL_LABEL: Record<(typeof channelValues)[number], string> = {
  airbnb: "Airbnb",
  vrbo: "Vrbo",
  booking: "Booking.com",
  direct: "Direct",
};

const STATUS_LABEL: Record<(typeof listingStatusValues)[number], string> = {
  active: "Active",
  paused: "Paused",
  draft: "Draft",
};

export function ListingDialog({
  mode,
  listing,
  properties,
  defaultCurrency,
  action,
  trigger,
  triggerClassName,
}: {
  mode: "create" | "edit";
  listing?: Listing;
  properties?: { id: string; name: string; kind: "apartment" | "space" }[];
  defaultCurrency: string;
  action: SaveAction;
  trigger: string;
  triggerClassName?: string;
}) {
  const router = useRouter();
  const [open, setOpen] = useState(false);
  const [state, formAction, pending] = useActionState<
    ActionResult<{ id: string }> | null,
    FormData
  >(async (previous, formData) => {
    const result = await action(previous, formData);
    if (result.ok) {
      setOpen(false);
      toastManager.add({
        title: mode === "create" ? "Listing added" : "Listing saved",
        type: "success",
      });
      if (mode === "create") router.push(`/listings/${result.data.id}`);
      else router.refresh();
    }
    return result;
  }, null);
  const defaults = listing
    ? listingToValues(listing)
    : emptyListingValues(defaultCurrency, properties?.[0]?.id ?? "");
  const {
    register,
    control,
    handleSubmit,
    setError,
    formState: { errors },
  } = useForm<ListingFormValues>({
    resolver: zodResolver(listingFormSchema),
    defaultValues: defaults,
    mode: "onTouched",
  });
  const selectedProperty = useWatch({ control, name: "propertyId" });
  const showLinks = hasChannelLinks(useWatch({ control, name: "channel" }));
  const isSpace =
    properties?.find((property) => property.id === selectedProperty)?.kind === "space";

  function submit(values: ListingFormValues) {
    const body = toListingBody(values, mode);
    if (!body) {
      setError("nightlyPrice", { message: "Enter a price, such as 325 or 325.50." });
      return;
    }
    const data = new FormData();
    data.set("payload", JSON.stringify(body));
    startTransition(() => formAction(data));
  }

  const serverError = state && !state.ok ? state.error : null;

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger className={triggerClassName ?? buttonClass({ size: "sm" })}>
        {trigger}
      </DialogTrigger>
      <DialogContent className="max-w-xl">
        <DialogTitle>{mode === "create" ? "Add a listing" : "Edit listing"}</DialogTitle>
        <DialogDescription>
          {showLinks
            ? "A listing is one channel's page for a property. The URLs must be https."
            : "A direct listing is booked on the Ebaar Homes website."}
        </DialogDescription>

        <form noValidate onSubmit={handleSubmit(submit)} className="mt-6 flex flex-col gap-5">
          {mode === "create" ? <PropertyField control={control} properties={properties} /> : null}

          <div className="grid grid-cols-1 gap-5 sm:grid-cols-2">
            <ChannelField control={control} />
            <StatusField control={control} />
          </div>

          <Field invalid={Boolean(errors.title)}>
            <FieldLabel>Title on the channel</FieldLabel>
            <Input {...register("title")} />
            {errors.title ? <FieldError match>{errors.title.message}</FieldError> : null}
          </Field>

          <div className="grid grid-cols-1 gap-5 sm:grid-cols-[minmax(0,2fr)_minmax(0,1fr)]">
            <Field invalid={Boolean(errors.nightlyPrice)}>
              <FieldLabel>{isSpace ? "Price per day" : "Nightly price"}</FieldLabel>
              <Input inputMode="decimal" placeholder="325.00" {...register("nightlyPrice")} />
              {errors.nightlyPrice ? (
                <FieldError match>{errors.nightlyPrice.message}</FieldError>
              ) : null}
            </Field>
            <Field invalid={Boolean(errors.currency)}>
              <FieldLabel>Currency</FieldLabel>
              <Input maxLength={3} autoCapitalize="characters" {...register("currency")} />
              {errors.currency ? <FieldError match>{errors.currency.message}</FieldError> : null}
            </Field>
          </div>

          {showLinks ? (
            <>
              <Field invalid={Boolean(errors.externalUrl)}>
                <FieldLabel>Listing page</FieldLabel>
                <Input
                  type="url"
                  inputMode="url"
                  placeholder="https://"
                  {...register("externalUrl")}
                />
                <FieldDescription>Optional. The public page guests see.</FieldDescription>
                {errors.externalUrl ? (
                  <FieldError match>{errors.externalUrl.message}</FieldError>
                ) : null}
              </Field>

              <Field invalid={Boolean(errors.icalImportUrl)}>
                <FieldLabel>iCal import URL</FieldLabel>
                <Input
                  type="url"
                  inputMode="url"
                  placeholder="https://"
                  {...register("icalImportUrl")}
                />
                <FieldDescription>
                  From the channel&apos;s calendar settings. Used by Sync now.
                </FieldDescription>
                {errors.icalImportUrl ? (
                  <FieldError match>{errors.icalImportUrl.message}</FieldError>
                ) : null}
              </Field>
            </>
          ) : null}

          <div aria-live="polite" className="min-h-5 font-sans text-body-sm text-danger">
            {serverError}
          </div>

          <div className="flex flex-wrap justify-end gap-3">
            <Button type="submit" loading={pending}>
              {mode === "create" ? "Add listing" : "Save listing"}
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  );
}

function toPropertyItems(
  properties: { id: string; name: string; kind: "apartment" | "space" }[] | undefined,
) {
  return (properties ?? []).map((property) => ({
    value: property.id,
    label: property.kind === "space" ? `${property.name} (space)` : property.name,
  }));
}

function PropertyField({
  control,
  properties,
}: {
  control: Control<ListingFormValues>;
  properties: { id: string; name: string; kind: "apartment" | "space" }[] | undefined;
}) {
  const { field } = useController({ control, name: "propertyId" });
  const onValueChange = useSelectChange(field.onChange);
  return (
    <Field>
      <FieldLabel>Property</FieldLabel>
      <Select items={toPropertyItems(properties)} value={field.value} onValueChange={onValueChange}>
        <SelectTrigger>
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {(properties ?? []).map((property) => (
            <SelectItem key={property.id} value={property.id}>
              {property.kind === "space" ? `${property.name} (space)` : property.name}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </Field>
  );
}

function ChannelField({ control }: { control: Control<ListingFormValues> }) {
  const { field } = useController({ control, name: "channel" });
  const onValueChange = useSelectChange(field.onChange);
  return (
    <Field>
      <FieldLabel>Channel</FieldLabel>
      <Select items={CHANNEL_LABEL} value={field.value} onValueChange={onValueChange}>
        <SelectTrigger>
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {channelValues.map((channel) => (
            <SelectItem key={channel} value={channel}>
              {CHANNEL_LABEL[channel]}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </Field>
  );
}

function StatusField({ control }: { control: Control<ListingFormValues> }) {
  const { field } = useController({ control, name: "status" });
  const onValueChange = useSelectChange(field.onChange);
  return (
    <Field>
      <FieldLabel>Status</FieldLabel>
      <Select items={STATUS_LABEL} value={field.value} onValueChange={onValueChange}>
        <SelectTrigger>
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {listingStatusValues.map((status) => (
            <SelectItem key={status} value={status}>
              {STATUS_LABEL[status]}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </Field>
  );
}
