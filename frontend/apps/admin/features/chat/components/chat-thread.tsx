"use client";

import { ArrowDown, ChevronDown, ChevronLeft } from "lucide-react";
import Link from "next/link";
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";

import type { StaffRole } from "@/lib/roles";
import { canSeeGuests } from "@/lib/roles";
import { Button, cn, MonoLabel, StatusPill } from "@superhost/ui";
import type { ChatCannedReply, ChatMessage, StaffChatConversation } from "@superhost/validation";

import { type ChatFoldItem, chatItemForSeq, foldChatItems } from "../fold";
import { chatTime, conversationName, latestSeq, staffLineLabel, waitTime } from "../messages";
import {
  INITIAL_STICK,
  isNearBottom,
  isOwnStaffSend,
  logOverflows,
  pillVisible,
  type StickState,
  stickStep,
} from "../stick";
import type { ChatConnectionMode } from "../types";
import { ChatComposer, type SendResult } from "./chat-composer";

/*
 * The thread pane (design-tokens.md §8.8, messages mirrored from §8.6): name, contacts, the guest
 * link for O/A/M, the first page, the status pill and Close/Reopen; the connection line; the
 * aria-live log with folded automatic replies and right-aligned staff bubbles; and the composer.
 * The log is the only scroller. It follows new content only while the reader is within 80 px of the
 * bottom; otherwise a NEW MESSAGE pill jumps to the first unseen message. Below 1024 px the thread is
 * a full screen with a back link (the workspace positions it).
 */

const CONNECTION_LABEL: Record<ChatConnectionMode, string> = {
  connecting: "CONNECTING…",
  live: "LIVE",
  polling: "UPDATES EVERY FEW SECONDS",
};

const GROUP_LABEL = "m-0 font-mono text-caption uppercase tracking-[0.08em] text-slate";
const LOG_GAP_PX = 12;

function bubbleClass(kind: ChatMessage["authorKind"]): string {
  if (kind === "staff") return "bg-ink text-paper";
  if (kind === "bot") return "bg-sand text-ink";
  return "bg-mist text-ink";
}

function phoneHref(phone: string): string {
  return `tel:${phone.replace(/[^+\d]/g, "")}`;
}

function prefersReducedMotion(): boolean {
  return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

function scrollLogToElement(log: HTMLElement, element: HTMLElement): void {
  const top = element.getBoundingClientRect().top - log.getBoundingClientRect().top + log.scrollTop;
  log.scrollTo({
    top: Math.max(0, top - LOG_GAP_PX),
    behavior: prefersReducedMotion() ? "auto" : "smooth",
  });
}

function scrollLogToBottom(log: HTMLElement): void {
  log.scrollTop = log.scrollHeight;
}

function AutoReply({
  item,
  open,
  onToggle,
}: {
  item: ChatFoldItem;
  open: boolean;
  onToggle: (seq: number, open: boolean) => void;
}) {
  const toggle = useCallback(() => onToggle(item.seq, open), [item.seq, onToggle, open]);
  const regionId = `chat-auto-${item.seq}`;
  const last = item.messages.at(-1);
  return (
    <div
      data-chat-item={item.seq}
      tabIndex={-1}
      className="flex max-w-[85%] flex-col items-start gap-1"
    >
      <button
        type="button"
        aria-expanded={open}
        aria-controls={regionId}
        onClick={toggle}
        className="inline-flex min-h-11 max-w-full cursor-pointer items-center gap-2 text-left font-mono text-caption uppercase tracking-[0.08em] text-slate hover:text-ink"
      >
        <span className="min-w-0 break-words">{item.header}</span>
        <ChevronDown
          aria-hidden="true"
          size={16}
          strokeWidth={1.5}
          className={cn(
            "shrink-0 transition-transform duration-fast motion-reduce:transition-none",
            open && "rotate-180",
          )}
        />
      </button>
      <div id={regionId} hidden={!open}>
        <div className="flex flex-col items-start gap-1">
          <p className="m-0 rounded-card-sm bg-sand px-3 py-2 font-sans text-body text-ink break-words whitespace-pre-wrap">
            {item.body}
          </p>
          {last ? (
            <time dateTime={last.createdAt} className="font-mono text-caption text-slate">
              {chatTime(last.createdAt)}
            </time>
          ) : null}
        </div>
      </div>
    </div>
  );
}

function visitorLabel(conversation: StaffChatConversation): string {
  return conversationName(conversation.contact?.name, conversation.guest?.name).toUpperCase();
}

export function ChatThread({
  role,
  conversation,
  messages,
  mode,
  cannedReplies,
  backHref,
  busy,
  error,
  onSend,
  onClose,
  onReopen,
}: {
  role: StaffRole;
  conversation: StaffChatConversation;
  messages: readonly ChatMessage[];
  mode: ChatConnectionMode;
  cannedReplies: readonly ChatCannedReply[];
  backHref: string;
  busy: boolean;
  error: string | null;
  onSend: (body: string) => Promise<SendResult>;
  onClose: () => void;
  onReopen: () => void;
}) {
  const logRef = useRef<HTMLDivElement | null>(null);
  const contentRef = useRef<HTMLDivElement | null>(null);
  const followRef = useRef(true);
  const stickRef = useRef<StickState>(INITIAL_STICK);
  const prevMaxRef = useRef(0);
  const messagesRef = useRef(messages);
  const itemsRef = useRef<ChatFoldItem[]>([]);
  const pendingBodyRef = useRef<string | null>(null);
  const [unseenSeq, setUnseenSeq] = useState<number | null>(null);
  const [overflowing, setOverflowing] = useState(false);
  const [overrides, setOverrides] = useState<Record<number, boolean>>({});

  const name = conversationName(conversation.contact?.name, conversation.guest?.name);
  const waiting = conversation.status === "open" && conversation.awaitingSince !== null;
  const guestLink = canSeeGuests(role) && conversation.guest ? conversation.guest : null;
  // The greeting belongs to the website widget; staff see the stored messages only.
  const items = useMemo(() => foldChatItems(messages, ""), [messages]);

  // The latest committed messages and items, read by the resize observer below.
  useLayoutEffect(() => {
    messagesRef.current = messages;
    itemsRef.current = items;
  }, [messages, items]);

  // The log's scroll rules run when its size changes, before paint: a new message is followed or
  // shows the pill, a staff member's own send and a new automatic answer always scroll, and growth
  // while the reader is at the bottom keeps the newest line in view. A resize (the keyboard, a
  // window change) re-checks the bottom and whether the log overflows at all.
  useEffect(() => {
    const log = logRef.current;
    const content = contentRef.current;
    if (!log || !content || typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(() => {
      setOverflowing(logOverflows(log.scrollHeight, log.clientHeight));
      const current = messagesRef.current;
      const maxSeq = latestSeq(current);
      const previous = prevMaxRef.current;
      if (maxSeq === previous) {
        if (followRef.current) scrollLogToBottom(log);
        return;
      }
      prevMaxRef.current = maxSeq;
      if (maxSeq === 0) {
        stickRef.current = INITIAL_STICK;
        setUnseenSeq(null);
        return;
      }
      const fresh = current.filter((message) => message.seq > previous);
      const firstNewSeq = fresh[0]?.seq ?? maxSeq;
      const autoStartSeq =
        itemsRef.current.find(
          (item) => item.kind === "auto" && item.seq >= firstNewSeq && item.messages.length === 2,
        )?.seq ?? null;
      const own = isOwnStaffSend(fresh, pendingBodyRef.current);
      if (own) pendingBodyRef.current = null;
      const step = stickStep(stickRef.current, {
        type: "content",
        firstNewSeq,
        autoStartSeq,
        own,
        initial: previous === 0,
        atBottom: followRef.current,
      });
      stickRef.current = step.state;
      setUnseenSeq(step.state.unseenSeq);
      if (step.scroll?.kind === "bottom") {
        followRef.current = true;
        scrollLogToBottom(log);
      } else if (step.scroll?.kind === "item") {
        followRef.current = false;
        const element = log.querySelector<HTMLElement>(`[data-chat-item="${step.scroll.seq}"]`);
        if (element) scrollLogToElement(log, element);
      }
    });
    observer.observe(content);
    observer.observe(log);
    return () => observer.disconnect();
  }, []);

  const onLogScroll = useCallback(() => {
    const log = logRef.current;
    if (!log) return;
    const atBottom = isNearBottom(log.scrollHeight - log.scrollTop - log.clientHeight);
    followRef.current = atBottom;
    const step = stickStep(stickRef.current, { type: "scrolled", atBottom });
    stickRef.current = step.state;
    setUnseenSeq(step.state.unseenSeq);
  }, []);

  const jumpToUnseen = useCallback(() => {
    const seq = stickRef.current.unseenSeq;
    stickRef.current = stickStep(stickRef.current, { type: "jumped" }).state;
    setUnseenSeq(null);
    const log = logRef.current;
    if (seq === null || !log) return;
    const item = chatItemForSeq(itemsRef.current, seq);
    const element = item ? log.querySelector<HTMLElement>(`[data-chat-item="${item.seq}"]`) : null;
    if (!element) return;
    followRef.current = false;
    scrollLogToElement(log, element);
    // The pill unmounts with this render, so focus moves to the message it pointed at.
    element.focus({ preventScroll: true });
  }, []);

  // The body is recorded before the request so the socket or the reply that delivers it is an own
  // send. A failed send clears it; a delivered one is cleared by the observer above.
  const sendFromThread = useCallback(
    async (body: string): Promise<SendResult> => {
      const value = body.trim();
      pendingBodyRef.current = value;
      const result = await onSend(value);
      if (!result.ok) pendingBodyRef.current = null;
      return result;
    },
    [onSend],
  );

  const toggleItem = useCallback((seq: number, open: boolean) => {
    setOverrides((current) => ({ ...current, [seq]: !open }));
  }, []);

  const showPill = pillVisible({ unseenSeq }, overflowing);

  return (
    <div className="flex h-full min-h-0 flex-col">
      <header className="shrink-0 border-b border-mortar px-4 py-3">
        <div className="mb-2 min-[1024px]:hidden">
          <Link
            href={backHref}
            className="inline-flex min-h-11 items-center gap-1 font-sans text-body-sm font-medium text-ink underline-offset-4 hover:underline"
          >
            <ChevronLeft aria-hidden="true" size={16} strokeWidth={1.5} />
            All conversations
          </Link>
        </div>
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div className="min-w-0">
            <h2 className="m-0 break-words font-sans text-subheading font-medium text-ink">
              {name}
            </h2>
            <div className="mt-1 flex flex-wrap items-center gap-x-4 gap-y-1 font-sans text-body-sm">
              {conversation.contact?.email ? (
                <a
                  href={`mailto:${conversation.contact.email}`}
                  className="inline-flex min-h-11 items-center text-ink underline underline-offset-4"
                >
                  {conversation.contact.email}
                </a>
              ) : null}
              {conversation.contact?.phone ? (
                <a
                  href={phoneHref(conversation.contact.phone)}
                  className="inline-flex min-h-11 items-center font-mono text-ink underline underline-offset-4"
                >
                  {conversation.contact.phone}
                </a>
              ) : null}
              {guestLink ? (
                <Link
                  href={`/guests/${guestLink.id}`}
                  className="inline-flex min-h-11 items-center font-medium text-ink underline underline-offset-4"
                >
                  Guest profile
                </Link>
              ) : null}
              {!conversation.contact?.email &&
              !conversation.contact?.phone &&
              !conversation.guest ? (
                <span className="inline-flex min-h-11 items-center text-slate">
                  No contact details yet.
                </span>
              ) : null}
            </div>
            {conversation.firstPage ? (
              <MonoLabel className="mt-1 block break-all">
                First page {conversation.firstPage}
              </MonoLabel>
            ) : null}
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <StatusPill
              domain="chat.conversation"
              status={waiting ? "waiting" : conversation.status}
              detail={waiting ? waitTime(conversation.awaitingSince) : undefined}
            />
            {conversation.guestRestriction ? (
              <StatusPill domain="guest.restriction" status={conversation.guestRestriction} />
            ) : null}
            {conversation.status === "open" ? (
              <Button type="button" variant="ghost" size="sm" disabled={busy} onClick={onClose}>
                Close
              </Button>
            ) : (
              <Button type="button" variant="ghost" size="sm" disabled={busy} onClick={onReopen}>
                Reopen
              </Button>
            )}
          </div>
        </div>
        {conversation.closedAt && conversation.status === "closed" ? (
          <MonoLabel className="mt-2 block">
            Closed {chatTime(conversation.closedAt)}
            {conversation.closedBy ? ` by ${conversation.closedBy.name}` : ""}
          </MonoLabel>
        ) : null}
      </header>

      <p
        role="status"
        aria-live="polite"
        className="m-0 shrink-0 border-b border-mortar bg-mist px-4 py-1.5 font-mono text-caption uppercase tracking-[0.08em] text-slate"
      >
        {CONNECTION_LABEL[mode]}
      </p>

      {error ? (
        <p
          role="alert"
          className="m-0 shrink-0 border-b border-mortar bg-paper px-4 py-2 font-sans text-body-sm text-danger"
        >
          {error}
        </p>
      ) : null}

      <div
        ref={logRef}
        onScroll={onLogScroll}
        className="flex min-h-0 flex-1 flex-col overflow-y-auto overscroll-contain px-4 py-4"
      >
        <div ref={contentRef} className="flex flex-col gap-4">
          <div
            role="log"
            aria-live="polite"
            aria-relevant="additions text"
            aria-label="Conversation messages"
            className="flex flex-col gap-4"
          >
            {messages.length === 0 ? (
              <p className="m-0 font-sans text-body-sm text-slate">No messages yet.</p>
            ) : null}
            {items.map((item) => {
              if (item.kind === "auto") {
                return (
                  <AutoReply
                    key={item.seq}
                    item={item}
                    open={overrides[item.seq] ?? item.open}
                    onToggle={toggleItem}
                  />
                );
              }

              const first = item.messages[0];
              const last = item.messages.at(-1);
              if (item.kind === "system") {
                return (
                  <div
                    key={item.seq}
                    data-chat-item={item.seq}
                    tabIndex={-1}
                    className="flex flex-col items-center gap-1"
                  >
                    {item.messages.map((message) => (
                      <p
                        key={message.id}
                        className="m-0 text-center font-sans text-body-sm text-slate"
                      >
                        {message.body}
                      </p>
                    ))}
                    <time dateTime={last?.createdAt} className="font-mono text-caption text-slate">
                      {chatTime(last?.createdAt ?? "")}
                    </time>
                  </div>
                );
              }

              const staff = item.kind === "staff";
              const label = staff
                ? staffLineLabel(first?.authorName ?? null)
                : visitorLabel(conversation);
              return (
                <div
                  key={item.seq}
                  data-chat-item={item.seq}
                  tabIndex={-1}
                  className={cn(
                    "flex max-w-[85%] flex-col gap-1",
                    staff ? "items-end self-end" : "items-start",
                  )}
                >
                  <p className={GROUP_LABEL}>{label}</p>
                  {item.messages.map((message) => (
                    <p
                      key={message.id}
                      className={cn(
                        "m-0 rounded-card-sm px-3 py-2 font-sans text-body break-words whitespace-pre-wrap",
                        bubbleClass(message.authorKind),
                      )}
                    >
                      {message.body}
                    </p>
                  ))}
                  <time dateTime={last?.createdAt} className="font-mono text-caption text-slate">
                    {chatTime(last?.createdAt ?? "")}
                  </time>
                </div>
              );
            })}
          </div>
        </div>
      </div>

      <div className="relative shrink-0">
        {showPill ? (
          <button
            type="button"
            onClick={jumpToUnseen}
            className="absolute bottom-full left-1/2 mb-2 inline-flex min-h-11 -translate-x-1/2 cursor-pointer items-center gap-2 rounded-btn bg-ink px-4 font-mono text-caption uppercase tracking-[0.08em] text-paper hover:bg-umber focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-sandy"
          >
            <ArrowDown aria-hidden="true" size={16} strokeWidth={1.5} />
            NEW MESSAGE
          </button>
        ) : null}
        <span aria-live="polite" className="sr-only">
          {showPill ? "New message" : ""}
        </span>
        <ChatComposer cannedReplies={cannedReplies} onSend={sendFromThread} />
      </div>
    </div>
  );
}
