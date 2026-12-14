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
import { formatDate, formatInstant } from "@/lib/dates";
import {
  Button,
  Card,
  Field,
  FieldDescription,
  FieldError,
  FieldLabel,
  Input,
  MonoLabel,
  SectionHeading,
  StatusPill,
  Table,
  TCell,
  THead,
  toastManager,
  TRow,
} from "@superhost/ui";
import type { IcalSyncResult, Listing } from "@superhost/validation";

import { syncIcalAction } from "../actions";

export function IcalPanel({
  listing,
  timezone,
  canEdit,
  saveAction,
}: {
  listing: Listing;
  timezone: string;
  canEdit: boolean;
  saveAction: (
    previous: ActionResult<{ id: string }> | null,
    formData: FormData,
  ) => Promise<ActionResult<{ id: string }>>;
}) {
  const router = useRouter();
  const [result, setResult] = useState<IcalSyncResult | null>(null);
  const [syncing, setSyncing] = useState(false);
  const [saveState, formAction, saving] = useActionState<
    ActionResult<{ id: string }> | null,
    FormData
  >(saveAction, null);
  const [url, setUrl] = useState(listing.icalImportUrl ?? "");

  const save = useCallback(() => {
    const data = new FormData();
    data.set("payload", JSON.stringify({ icalImportUrl: url.trim() || null }));
    startTransition(() => formAction(data));
  }, [formAction, url]);

  const sync = useCallback(() => {
    setSyncing(true);
    startTransition(async () => {
      const outcome = await syncIcalAction(listing.id);
      setSyncing(false);
      if (outcome.ok) {
        setResult(outcome.data);
        toastManager.add({ title: "Calendar synced", type: "success" });
        router.refresh();
      } else {
        toastManager.add({
          title: "Sync failed",
          description: outcome.error,
          type: "error",
          priority: "high",
        });
        router.refresh();
      }
    });
  }, [listing.id, router]);

  const onSubmit = useCallback(
    (event: FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      save();
    },
    [save],
  );
  const onUrlChange = useCallback((event: ChangeEvent<HTMLInputElement>) => {
    setUrl(event.target.value);
  }, []);

  const saveError = saveState && !saveState.ok ? saveState.error : null;
  const feedUrlError = saveState && !saveState.ok ? saveState.fields?.icalImportUrl : undefined;

  return (
    <Card size="sm" className="flex flex-col gap-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <SectionHeading as="h2" className="text-subheading-lg md:text-subheading-lg">
          iCal import
        </SectionHeading>
        {listing.lastSyncStatus ? (
          <StatusPill domain="ical.sync" status={listing.lastSyncStatus} dot />
        ) : (
          <MonoLabel>Never synced</MonoLabel>
        )}
      </div>

      {canEdit ? (
        <form noValidate onSubmit={onSubmit} className="flex flex-col gap-3">
          <Field invalid={Boolean(feedUrlError)}>
            <FieldLabel>Feed URL</FieldLabel>
            <div className="flex flex-col gap-2 sm:flex-row">
              <Input
                type="url"
                inputMode="url"
                placeholder="https://"
                value={url}
                onChange={onUrlChange}
                aria-invalid={feedUrlError ? true : undefined}
              />
              <Button type="submit" variant="ghost" loading={saving} className="shrink-0">
                Save URL
              </Button>
            </div>
            <FieldDescription>
              Only https feeds. Private network addresses are refused.
            </FieldDescription>
            <FieldError match={Boolean(feedUrlError)}>{feedUrlError}</FieldError>
          </Field>
          {saveError ? (
            <p role="alert" className="m-0 font-sans text-body-sm text-danger">
              {saveError}
            </p>
          ) : null}
        </form>
      ) : null}

      <div className="flex flex-wrap items-center gap-4">
        <Button onClick={sync} loading={syncing} disabled={!listing.icalImportUrl || !canEdit}>
          Sync now
        </Button>
        <MonoLabel>
          {listing.lastSyncedAt
            ? `Last synced ${formatInstant(listing.lastSyncedAt, timezone)}`
            : "Not synced yet"}
        </MonoLabel>
      </div>

      {listing.lastSyncError ? (
        <p className="m-0 font-sans text-body-sm text-danger">
          Last sync failed: {listing.lastSyncError}
        </p>
      ) : null}

      {result ? <SyncResult result={result} /> : null}
    </Card>
  );
}

function SyncResult({ result }: { result: IcalSyncResult }) {
  const counts: [string, number][] = [
    ["Reservations created", result.reservationsCreated],
    ["Reservations updated", result.reservationsUpdated],
    ["Reservations cancelled", result.reservationsCancelled],
    ["Blocks created", result.blocksCreated],
    ["Blocks removed", result.blocksDeleted],
  ];
  return (
    <div className="flex flex-col gap-4 rounded-card-sm bg-mist p-4">
      <dl className="m-0 grid grid-cols-2 gap-4 md:grid-cols-5">
        {counts.map(([label, value]) => (
          <div key={label} className="flex flex-col gap-1">
            <dt>
              <MonoLabel>{label}</MonoLabel>
            </dt>
            <dd className="m-0 font-display text-subheading-lg text-ink">{value}</dd>
          </div>
        ))}
      </dl>
      {result.conflicts.length > 0 ? (
        <div className="flex flex-col gap-2">
          <p className="m-0 font-sans text-body-sm font-medium text-ink">
            {result.conflicts.length} {result.conflicts.length === 1 ? "event" : "events"} skipped
            because they overlap a stay
          </p>
          <Table label="Blocked dates from the feed">
            <THead>
              <TRow>
                <TCell header className="xl:w-[1%] xl:whitespace-nowrap">
                  Dates
                </TCell>
                <TCell header className="xl:w-full">
                  Reason
                </TCell>
              </TRow>
            </THead>
            <tbody>
              {result.conflicts.map((conflict) => (
                <TRow key={`${conflict.uid}-${conflict.start}`}>
                  <TCell
                    label="Dates"
                    className="xl:w-[1%] xl:whitespace-nowrap font-mono text-caption uppercase"
                  >
                    {formatDate(conflict.start)} to {formatDate(conflict.end)}
                  </TCell>
                  <TCell label="Reason" className="font-sans text-body-sm xl:w-full">
                    {conflict.reason}
                  </TCell>
                </TRow>
              ))}
            </tbody>
          </Table>
        </div>
      ) : (
        <p className="m-0 font-sans text-body-sm text-slate">
          No conflicts. Every event was applied.
        </p>
      )}
    </div>
  );
}
