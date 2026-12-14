"use client";

/* The scrollable table region is keyboard reachable so narrow layouts can be navigated without a mouse. */
/* oxlint-disable jsx-a11y/no-noninteractive-tabindex */

import { useCallback, useState } from "react";

import { Card, Checkbox, toastManager } from "@superhost/ui";
import type { NotificationTopic, PreferenceChannel } from "@superhost/validation";

import { setPreferenceAction } from "../actions";
import {
  applyChange,
  type Cell,
  cellFor,
  CHANNEL_LABEL,
  CHANNEL_ORDER,
  TOPIC_LABEL,
} from "../preferences";
import type { Preferences } from "../types";

/*
 * "What we send you" (design-tokens.md §9.5): one row per topic, one checkbox per channel. A dash is a
 * channel this guest never gets; a locked pair is always on. Each change is saved on its own
 * (api.md §32.7) and rolls back if the API refuses it.
 */

const SAVE_FAILED = "Could not save that. Try again.";

type Toggle = (topic: NotificationTopic, channel: PreferenceChannel, enabled: boolean) => void;

export function PreferencesTable({ preferences: initial }: { preferences: Preferences }) {
  const [preferences, setPreferences] = useState(initial);
  const [error, setError] = useState<string | null>(null);

  const toggle = useCallback<Toggle>(async (topic, channel, enabled) => {
    setError(null);
    setPreferences((current) => applyChange(current, { topic, channel, enabled }));
    const result = await setPreferenceAction({ topic, channel, enabled }).catch(() => null);
    if (result?.ok) {
      setPreferences(result.data);
      toastManager.add({ title: "Saved.", type: "success" });
      return;
    }
    // Put this one pair back; the other pairs keep whatever the guest has set since.
    setPreferences((current) => applyChange(current, { topic, channel, enabled: !enabled }));
    setError(result?.ok === false ? result.error : SAVE_FAILED);
  }, []);

  return (
    <div className="flex min-w-0 flex-col gap-4">
      <ul className="m-0 grid min-w-0 list-none grid-cols-1 gap-3 p-0 sm:hidden">
        {preferences.topics.map((topic) => (
          <li key={topic.topic} className="min-w-0">
            <Card
              as="article"
              size="sm"
              className="flex min-w-0 flex-col gap-2 border border-mortar"
            >
              <h3 className="m-0 font-sans text-body font-medium text-ink">
                {TOPIC_LABEL[topic.topic]}
              </h3>
              <div className="flex min-w-0 flex-col divide-y divide-mortar">
                {CHANNEL_ORDER.map((channel) => (
                  <div key={channel} className="flex min-h-11 items-center justify-between gap-3">
                    <span className="font-mono text-caption uppercase text-slate">
                      {CHANNEL_LABEL[channel]}
                    </span>
                    <div className="flex min-h-11 shrink-0 items-center justify-end">
                      <PairControl
                        topic={topic.topic}
                        channel={channel}
                        cell={cellFor(topic, channel)}
                        onToggle={toggle}
                      />
                    </div>
                  </div>
                ))}
              </div>
            </Card>
          </li>
        ))}
      </ul>

      <div
        role="region"
        aria-label="What we send you"
        tabIndex={0}
        className="hidden min-w-0 max-w-5xl overflow-x-auto rounded-card-sm border border-mortar bg-paper focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-clay sm:block"
      >
        <table
          aria-label="What we send you"
          className="w-full table-fixed border-collapse font-sans text-body-sm text-ink"
        >
          <colgroup>
            <col className="w-[34%]" />
            <col className="w-[22%]" />
            <col className="w-[22%]" />
            <col className="w-[22%]" />
          </colgroup>
          <thead className="bg-mist">
            <tr className="h-11">
              <th
                scope="col"
                className="px-4 text-left font-mono text-caption font-normal uppercase text-slate"
              >
                Topic
              </th>
              {CHANNEL_ORDER.map((channel) => (
                <th
                  key={channel}
                  scope="col"
                  className="px-4 text-left font-mono text-caption font-normal uppercase text-slate"
                >
                  {CHANNEL_LABEL[channel]}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {preferences.topics.map((topic) => (
              <tr key={topic.topic} className="h-[52px] border-b border-mortar last:border-b-0">
                <th scope="row" className="px-4 py-3 text-left font-medium text-ink">
                  {TOPIC_LABEL[topic.topic]}
                </th>
                {CHANNEL_ORDER.map((channel) => (
                  <td key={channel} className="px-4 py-3 align-middle">
                    <PairControl
                      topic={topic.topic}
                      channel={channel}
                      cell={cellFor(topic, channel)}
                      onToggle={toggle}
                    />
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {error ? (
        <p role="alert" className="m-0 font-sans text-body-sm text-danger">
          {error}
        </p>
      ) : null}
    </div>
  );
}

function PairControl({
  topic,
  channel,
  cell,
  onToggle,
}: {
  topic: NotificationTopic;
  channel: PreferenceChannel;
  cell: Cell;
  onToggle: Toggle;
}) {
  const name = `${TOPIC_LABEL[topic]}, ${CHANNEL_LABEL[channel]}`;
  const onCheckedChange = useCallback(
    (checked: boolean) => onToggle(topic, channel, checked),
    [channel, onToggle, topic],
  );

  if (cell.state === "absent") {
    return (
      <span className="font-mono text-body-sm text-slate">
        <span aria-hidden="true">–</span>
        <span className="sr-only">Not sent</span>
      </span>
    );
  }
  if (cell.state === "locked") {
    return (
      <span className="inline-flex items-center gap-2">
        <Checkbox checked disabled aria-label={`${name}: always on`} />
        <span className="font-mono text-caption text-slate">Always on</span>
      </span>
    );
  }
  return <Checkbox checked={cell.enabled} aria-label={name} onCheckedChange={onCheckedChange} />;
}
