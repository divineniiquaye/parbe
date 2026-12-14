"use client";

import { useRouter } from "next/navigation";
import { useCallback, useTransition } from "react";

import { formatDate } from "@/lib/dates";
import { Button, Card, MonoLabel, Tag, toastManager } from "@superhost/ui";
import { type ContactMessage, type ContactMessageStatus, formatPhone } from "@superhost/validation";

import { setMessageStatusAction } from "../actions";

const STATUS_CLASS: Record<ContactMessageStatus, string> = {
  new: "bg-sandy text-ink",
  read: "bg-mist text-slate",
  closed: "bg-ink text-paper",
};

const STATUS_LABEL: Record<ContactMessageStatus, string> = {
  new: "New",
  read: "Read",
  closed: "Closed",
};

function MessageCard({ message }: { message: ContactMessage }) {
  const router = useRouter();
  const [pending, startTransition] = useTransition();

  const run = useCallback(
    (status: ContactMessageStatus, title: string) => {
      startTransition(async () => {
        const result = await setMessageStatusAction(message.id, status);
        if (result.ok) {
          toastManager.add({ title, type: "success" });
          router.refresh();
        } else {
          toastManager.add({
            title: "Could not update the message",
            description: result.error,
            type: "error",
            priority: "high",
          });
        }
      });
    },
    [message.id, router],
  );

  const markRead = useCallback(() => run("read", "Marked read"), [run]);
  const close = useCallback(() => run("closed", "Message closed"), [run]);
  const reopen = useCallback(() => run("new", "Message reopened"), [run]);

  const phoneHref = message.phone ? `tel:${message.phone.replace(/[^+\d]/g, "")}` : null;

  return (
    <Card as="article" size="sm" className="flex flex-col gap-4">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="flex min-w-0 flex-col gap-1">
          <div className="flex flex-wrap items-center gap-2">
            <h2 className="m-0 font-sans text-subheading font-medium text-ink">{message.name}</h2>
            <Tag className={STATUS_CLASS[message.status]}>{STATUS_LABEL[message.status]}</Tag>
          </div>
          <MonoLabel>{formatDate(message.createdAt.slice(0, 10))}</MonoLabel>
        </div>
        <div className="flex flex-wrap gap-2">
          {message.status === "new" ? (
            <>
              <Button size="sm" variant="ghost" loading={pending} onClick={markRead}>
                Mark read
              </Button>
              <Button size="sm" variant="ghost" loading={pending} onClick={close}>
                Close
              </Button>
            </>
          ) : null}
          {message.status === "read" ? (
            <>
              <Button size="sm" variant="ghost" loading={pending} onClick={close}>
                Close
              </Button>
              <Button size="sm" variant="ghost" loading={pending} onClick={reopen}>
                Reopen
              </Button>
            </>
          ) : null}
          {message.status === "closed" ? (
            <Button size="sm" variant="ghost" loading={pending} onClick={reopen}>
              Reopen
            </Button>
          ) : null}
        </div>
      </div>

      <div className="flex flex-col gap-2">
        <h3 className="m-0 font-sans text-body font-medium text-ink">{message.subject}</h3>
        <p className="m-0 whitespace-pre-line break-words font-sans text-body-sm leading-[1.6] text-slate">
          {message.message}
        </p>
      </div>

      <div className="flex flex-wrap items-center gap-x-5 gap-y-2 border-t border-mortar pt-3 font-sans text-body-sm">
        <a
          href={`mailto:${message.email}`}
          className="inline-flex min-h-11 items-center font-medium text-ink underline underline-offset-4"
        >
          {message.email}
        </a>
        {message.phone && phoneHref ? (
          <a
            href={phoneHref}
            className="inline-flex min-h-11 items-center font-mono text-ink underline underline-offset-4"
          >
            {formatPhone(message.phone)}
          </a>
        ) : null}
        {message.handledBy ? (
          <span className="font-sans text-body-sm text-slate">
            Handled by {message.handledBy.name}
          </span>
        ) : null}
      </div>
    </Card>
  );
}

export function MessagesBoard({ messages }: { messages: ContactMessage[] }) {
  return (
    <div className="flex flex-col gap-4">
      {messages.map((message) => (
        <MessageCard key={message.id} message={message} />
      ))}
    </div>
  );
}
