import Link from "next/link";

import { formatInstant } from "@/lib/dates";
import { MonoLabel, Table, TCell, THead, TRow } from "@superhost/ui";
import type { AuditEntry } from "@superhost/validation";

import { AUDIT_ENTITY_LABELS, entityHref } from "../entities";

// Audit rows: when, who, the action in mono, and the entity with a link where one exists.
// Each row opens to show the stored before and after JSON (the API redacts secrets before it stores
// them).
export function AuditTable({ entries, timeZone }: { entries: AuditEntry[]; timeZone: string }) {
  return (
    <Table label="Audit log">
      <THead>
        <TRow>
          <TCell header className="xl:w-[1%] xl:whitespace-nowrap">
            When
          </TCell>
          <TCell header>Who</TCell>
          <TCell header className="xl:w-full">
            Action
          </TCell>
          <TCell header>Entity</TCell>
        </TRow>
      </THead>
      <tbody>
        {entries.map((entry) => {
          const href = entityHref(entry.entityType, entry.entityId);
          const hasChanges = Object.keys(entry.changes ?? {}).length > 0;
          return (
            <TRow key={entry.id}>
              <TCell label="When" className="xl:w-[1%] xl:whitespace-nowrap font-mono">
                {formatInstant(entry.createdAt, timeZone)}
              </TCell>
              <TCell label="Who">{entry.actor?.name ?? "System"}</TCell>
              <TCell label="Action" className="font-mono xl:w-full">
                <span className="break-all">{entry.action}</span>
                {hasChanges ? (
                  <details className="mt-2">
                    <summary className="inline-flex min-h-11 cursor-pointer items-center font-sans text-body-sm font-medium text-ink underline underline-offset-4">
                      Changes
                    </summary>
                    <pre className="m-0 max-h-72 overflow-auto rounded-btn-sm bg-mist p-3 font-mono text-caption leading-[1.5] text-ink whitespace-pre-wrap break-all">
                      {JSON.stringify(entry.changes, null, 2)}
                    </pre>
                  </details>
                ) : null}
              </TCell>
              <TCell label="Entity">
                <MonoLabel>{AUDIT_ENTITY_LABELS[entry.entityType] ?? entry.entityType}</MonoLabel>
                {href ? (
                  <Link
                    href={href}
                    className="mt-1 block min-h-11 py-2 font-sans text-body-sm font-medium text-ink underline underline-offset-4"
                  >
                    Open
                  </Link>
                ) : null}
              </TCell>
            </TRow>
          );
        })}
      </tbody>
    </Table>
  );
}
