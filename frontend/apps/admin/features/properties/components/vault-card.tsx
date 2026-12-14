"use client";

import { Eye, EyeOff, Lock } from "lucide-react";
import Link from "next/link";
import { useCallback, useState } from "react";

import { ButtonLink, Card, cn, MonoLabel } from "@superhost/ui";

export function VaultCard({
  wifiName,
  wifiPassword,
  doorCode,
  editHref,
}: {
  wifiName?: string;
  wifiPassword: string | null;
  doorCode: string | null;
  editHref?: string;
}) {
  const empty = !wifiName && !wifiPassword && !doorCode;
  return (
    <Card tone="ink" size="sm" className="flex flex-col gap-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-3">
          <Lock aria-hidden="true" size={18} strokeWidth={1.5} className="text-sandy" />
          <MonoLabel tone="inverse">Vault</MonoLabel>
        </div>
        {editHref ? (
          <ButtonLink as={Link} href={editHref} variant="inverse" size="sm">
            Change access details
          </ButtonLink>
        ) : null}
      </div>
      {empty ? (
        <p className="m-0 max-w-prose font-sans text-body-sm text-mortar">
          No Wi-Fi network, Wi-Fi password or door code is stored. Add them on the edit page when
          this property has them.
        </p>
      ) : null}
      <dl
        className={cn(
          "m-0 grid gap-6",
          wifiName === undefined ? "sm:grid-cols-2" : "sm:grid-cols-3",
        )}
      >
        {wifiName !== undefined ? (
          <div className="flex flex-col gap-2">
            <dt>
              <MonoLabel tone="inverse">Wifi network</MonoLabel>
            </dt>
            <dd className="m-0 font-sans text-body text-paper">{wifiName || "Not set"}</dd>
          </div>
        ) : null}
        <Secret label="Wifi password" value={wifiPassword} />
        <Secret label="Door code" value={doorCode} />
      </dl>
    </Card>
  );
}

function Secret({ label, value }: { label: string; value: string | null }) {
  const [revealed, setRevealed] = useState(false);
  const toggleRevealed = useCallback(() => setRevealed((current) => !current), []);
  const hasValue = Boolean(value);
  return (
    <div className="flex flex-col gap-2">
      <dt>
        <MonoLabel tone="inverse">{label}</MonoLabel>
      </dt>
      <dd className="m-0 flex flex-wrap items-center gap-3">
        <span
          className={cn(
            "font-mono text-body tracking-[0.08em] text-paper",
            !revealed && hasValue && "select-none",
          )}
        >
          {!hasValue ? "Not set" : revealed ? value : "••••••"}
        </span>
        {hasValue ? (
          <button
            type="button"
            aria-pressed={revealed}
            aria-label={`${revealed ? "Hide" : "Reveal"} ${label.toLowerCase()}`}
            onClick={toggleRevealed}
            className="inline-flex size-11 cursor-pointer items-center justify-center rounded-btn-sm text-paper hover:bg-umber"
          >
            {revealed ? (
              <EyeOff aria-hidden="true" size={18} strokeWidth={1.5} />
            ) : (
              <Eye aria-hidden="true" size={18} strokeWidth={1.5} />
            )}
          </button>
        ) : null}
      </dd>
    </div>
  );
}
