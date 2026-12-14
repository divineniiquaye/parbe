"use client";

import { Send } from "lucide-react";
import { useCallback, useRef, useState } from "react";

import { Button, Field, FieldLabel, Textarea } from "@superhost/ui";
import type { ChatCannedReply } from "@superhost/validation";

import { canSend, composerKeyDecision } from "../composer-keys";
import { CannedRepliesPicker } from "./canned-replies-picker";

/*
 * The thread composer (§8.8, §8.6): a 1..2000 Textarea, Enter sends and Shift+Enter makes a new line.
 * An IME-composing Enter and an empty or whitespace body never send (composer-keys.ts). A Canned
 * replies Combobox inserts text, and errors show in an aria-live line above it that takes no space
 * when empty. The bottom pads the safe area so a phone's home bar never covers the Send button.
 */

export interface SendResult {
  ok: boolean;
  error?: string;
}

export function ChatComposer({
  cannedReplies,
  onSend,
}: {
  cannedReplies: readonly ChatCannedReply[];
  onSend: (body: string) => Promise<SendResult>;
}) {
  const [body, setBody] = useState("");
  const [sending, setSending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const sendingRef = useRef(false);

  const send = useCallback(async () => {
    const value = body.trim();
    if (!canSend(value) || sendingRef.current) return;
    sendingRef.current = true;
    setSending(true);
    setError(null);
    const result = await onSend(value);
    sendingRef.current = false;
    setSending(false);
    if (result.ok) {
      setBody("");
      return;
    }
    setError(result.error ?? "Could not send. Try again.");
  }, [body, onSend]);

  const submit = useCallback(
    (event: { preventDefault(): void }) => {
      event.preventDefault();
      void send();
    },
    [send],
  );

  const onChange = useCallback((event: { target: { value: string } }) => {
    setBody(event.target.value);
  }, []);

  const onKeyDown = useCallback(
    (event: {
      key: string;
      shiftKey: boolean;
      preventDefault(): void;
      nativeEvent: { isComposing: boolean; keyCode: number };
    }) => {
      const decision = composerKeyDecision(
        {
          key: event.key,
          shiftKey: event.shiftKey,
          isComposing: event.nativeEvent.isComposing,
          keyCode: event.nativeEvent.keyCode,
        },
        body,
      );
      if (decision.preventDefault) event.preventDefault();
      if (decision.send) void send();
    },
    [body, send],
  );

  const insert = useCallback((text: string) => {
    setBody((current) => (current.trim() ? `${current.trimEnd()}\n${text}` : text));
  }, []);

  return (
    <div className="shrink-0 border-t border-mortar px-3 pt-3 pb-[calc(0.75rem_+_env(safe-area-inset-bottom))]">
      <p
        aria-live="polite"
        className={error ? "m-0 mb-2 font-sans text-body-sm text-danger" : "sr-only"}
      >
        {error ?? ""}
      </p>
      <form onSubmit={submit} className="flex items-end gap-2">
        <Field className="min-w-0 flex-1">
          <FieldLabel className="sr-only">Reply</FieldLabel>
          <Textarea
            value={body}
            maxLength={2000}
            placeholder="Write a reply"
            className="max-h-[calc(5lh_+_1.25rem)] min-h-11 resize-none overflow-y-auto py-2.5"
            onChange={onChange}
            onKeyDown={onKeyDown}
          />
        </Field>
        <Button
          type="submit"
          aria-label="Send reply"
          className="size-11 shrink-0 px-0"
          disabled={!canSend(body)}
          loading={sending}
        >
          <Send aria-hidden="true" size={20} strokeWidth={1.5} />
        </Button>
      </form>
      <div className="mt-2 flex flex-wrap items-center justify-between gap-2">
        <CannedRepliesPicker replies={cannedReplies} onInsert={insert} />
        {body.length > 1800 ? (
          <span className="font-mono text-caption text-slate">{body.length}/2000</span>
        ) : null}
      </div>
    </div>
  );
}
