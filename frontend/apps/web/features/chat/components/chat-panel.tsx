"use client";

import { ArrowDown, ChevronDown, Send, X } from "lucide-react";
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";

import { Button, cn, Field, FieldLabel, SheetClose, SheetTitle, Textarea } from "@superhost/ui";
import type { ChatBotAnswerChip, ChatContactValues, ChatMessage } from "@superhost/validation";

import { type ChatFoldItem, chatItemForSeq, foldChatItems } from "../fold";
import { chatTime, latestSeq } from "../messages";
import { INITIAL_STICK, isNearBottom, type StickState, stickStep } from "../stick";
import type { ChatConnectionMode } from "../types";
import type { ChatController, ContactResult } from "../use-chat";
import { ChatContactForm } from "./chat-contact-form";

const CLOSE_BUTTON =
  "inline-flex size-11 shrink-0 cursor-pointer items-center justify-center rounded-btn-sm text-paper hover:bg-umber";
const TITLE = "m-0 font-sans text-body font-medium text-paper outline-none";
const LABEL = "font-mono text-caption uppercase tracking-[0.08em] text-slate";
const LOG_GAP_PX = 12;

const CONNECTION_LABEL: Record<ChatConnectionMode, string> = {
  connecting: "CONNECTING…",
  live: "LIVE",
  polling: "UPDATES EVERY FEW SECONDS",
};

function bubbleClass(message: ChatMessage): string {
  if (message.authorKind === "visitor") return "bg-ink text-paper";
  if (message.authorKind === "staff") return "bg-mist text-ink";
  return "bg-sand text-ink";
}

function staffLabel(message: ChatMessage): string {
  return `${(message.authorName ?? "Team").toUpperCase()} · EBAAR HOMES`;
}

function prefersReducedMotion(): boolean {
  return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

function fitComposer(element: HTMLElement | null): void {
  if (!element) return;
  element.setAttribute("rows", "1");
  element.style.height = "auto";
  const borders = element.offsetHeight - element.clientHeight;
  element.style.height = `${element.scrollHeight + borders}px`;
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

function QuickReplyButton({
  answer,
  disabled,
  onSelect,
}: {
  answer: ChatBotAnswerChip;
  disabled: boolean;
  onSelect: (botAnswerId: string) => Promise<void> | void;
}) {
  const select = useCallback(() => {
    void onSelect(answer.id);
  }, [answer.id, onSelect]);
  return (
    <Button
      type="button"
      variant="ghost"
      size="sm"
      className="min-h-11 whitespace-normal text-left"
      disabled={disabled}
      onClick={select}
    >
      {answer.question}
    </Button>
  );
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

export function ChatPanel({
  controller,
  mobile,
  onClose,
}: {
  controller: ChatController;
  mobile: boolean;
  onClose: () => void;
}) {
  const {
    messages,
    greeting,
    starting,
    startError,
    botAnswers,
    quickBusy,
    contactBusy,
    contactOpen,
    held,
    signedIn,
    conversation,
    sending,
    sendError,
    mode,
    retry: retrySession,
    submitFree,
    sessionLoaded,
    sendHeld,
    cancelHeld,
    quickReply,
    showContact,
    hideContact,
    contact,
    reportView,
    markSeen,
  } = controller;

  const [body, setBody] = useState("");
  const [chipsOpen, setChipsOpen] = useState<boolean | null>(null);
  const [unseenSeq, setUnseenSeq] = useState<number | null>(null);
  const [overrides, setOverrides] = useState<Record<number, boolean>>({});
  const composerRef = useRef<HTMLElement | null>(null);
  const titleRef = useRef<HTMLHeadingElement | null>(null);
  const logRef = useRef<HTMLDivElement | null>(null);
  const contentRef = useRef<HTMLDivElement | null>(null);
  const followRef = useRef(true);
  const stickRef = useRef<StickState>(INITIAL_STICK);
  const prevMaxRef = useRef(0);

  const items = useMemo(() => foldChatItems(messages, greeting), [messages, greeting]);

  // A phone opens on the panel title, not the composer: focusing a field would raise the keyboard
  // over the greeting and the questions. A desktop opens on the composer.
  useEffect(() => {
    fitComposer(composerRef.current);
    const target = window.matchMedia("(pointer: coarse)").matches
      ? titleRef.current
      : composerRef.current;
    const frame = requestAnimationFrame(() => target?.focus());
    return () => cancelAnimationFrame(frame);
  }, []);

  // The latest committed messages and items, read by the resize observer below.
  const messagesRef = useRef(messages);
  const itemsRef = useRef(items);
  useLayoutEffect(() => {
    messagesRef.current = messages;
    itemsRef.current = items;
  }, [messages, items]);

  // The log's scroll rules run when its content changes size, before paint: new messages (follow
  // them, anchor a new quick answer to its top, or show the pill), and any growth while the reader
  // is at the bottom (the questions, the contact form, a late font). Not while anchored to an answer.
  useEffect(() => {
    const log = logRef.current;
    const content = contentRef.current;
    if (!log || !content || typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(() => {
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
      const step = stickStep(stickRef.current, {
        type: "content",
        firstNewSeq,
        autoStartSeq,
        own: fresh.some((message) => message.authorKind === "visitor"),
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
      if (followRef.current) reportView(true);
    });
    observer.observe(content);
    return () => observer.disconnect();
  }, [reportView]);

  // The offline form and the talk form open at the bottom, where the composer is.
  const formOpen = contactOpen || held !== null;
  useEffect(() => {
    const log = logRef.current;
    if (!formOpen || !log) return;
    followRef.current = true;
    scrollLogToBottom(log);
  }, [formOpen]);

  // The newest staff reply is read once half of it is on screen (design-tokens.md §8.6), whether or
  // not the reader is at the bottom. A hidden tab never reads it (`markSeen` checks).
  const newestStaff = useMemo(() => {
    const item = items.findLast((entry) => entry.kind === "staff");
    const seq = item?.messages.at(-1)?.seq;
    return item && seq !== undefined ? { itemSeq: item.seq, seq } : null;
  }, [items]);
  useEffect(() => {
    const log = logRef.current;
    if (!newestStaff || !log || typeof IntersectionObserver === "undefined") return;
    const element = log.querySelector<HTMLElement>(`[data-chat-item="${newestStaff.itemSeq}"]`);
    if (!element) return;
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((entry) => entry.isIntersecting)) markSeen(newestStaff.seq);
      },
      { root: log, threshold: 0.5 },
    );
    observer.observe(element);
    return () => observer.disconnect();
  }, [newestStaff, markSeen]);

  const onLogScroll = useCallback(() => {
    const log = logRef.current;
    if (!log) return;
    const atBottom = isNearBottom(log.scrollHeight - log.scrollTop - log.clientHeight);
    followRef.current = atBottom;
    const step = stickStep(stickRef.current, { type: "scrolled", atBottom });
    stickRef.current = step.state;
    setUnseenSeq(step.state.unseenSeq);
    reportView(atBottom);
  }, [reportView]);

  const jumpToUnseen = useCallback(() => {
    const seq = stickRef.current.unseenSeq;
    stickRef.current = stickStep(stickRef.current, { type: "jumped" }).state;
    setUnseenSeq(null);
    const log = logRef.current;
    if (seq === null || !log) return;
    const item = chatItemForSeq(items, seq);
    const element = item ? log.querySelector<HTMLElement>(`[data-chat-item="${item.seq}"]`) : null;
    if (element) {
      followRef.current = false;
      scrollLogToElement(log, element);
      // The pill unmounts with this render, so focus moves to the message it pointed at.
      element.focus({ preventScroll: true });
    } else {
      composerRef.current?.focus();
    }
    markSeen(seq);
  }, [items, markSeen]);

  // A sent message clears the composer and returns it to one row.
  const clearComposer = useCallback(() => {
    if (composerRef.current) composerRef.current.style.height = "";
    setBody("");
  }, []);

  const submit = useCallback(async () => {
    const value = body.trim();
    // While a message is held the form has the send; before the session loads nothing is sent.
    if (!value || sending || held !== null || !sessionLoaded) return;
    const sent = await submitFree(value);
    if (sent) clearComposer();
  }, [body, clearComposer, held, sending, sessionLoaded, submitFree]);

  const onSubmit = useCallback(
    (event: { preventDefault(): void }) => {
      event.preventDefault();
      void submit();
    },
    [submit],
  );
  const onChange = useCallback((event: { target: { value: string } }) => {
    setBody(event.target.value);
    fitComposer(composerRef.current);
  }, []);
  const onKeyDown = useCallback(
    (event: {
      key: string;
      shiftKey: boolean;
      preventDefault(): void;
      nativeEvent: { isComposing: boolean };
    }) => {
      if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing) {
        event.preventDefault();
        void submit();
      }
    },
    [submit],
  );

  const retry = useCallback(() => {
    void retrySession();
  }, [retrySession]);

  const chooseQuick = useCallback(
    (botAnswerId: string) => {
      // Choosing a question folds the list again (design-tokens.md §8.6).
      setChipsOpen(false);
      void quickReply(botAnswerId);
    },
    [quickReply],
  );

  const sendHeldWithContact = useCallback(
    async (values: ChatContactValues): Promise<ContactResult> => {
      const result = await sendHeld(values);
      if (result.sent) clearComposer();
      return result;
    },
    [clearComposer, sendHeld],
  );
  const sendHeldWithoutDetails = useCallback(async (): Promise<ContactResult> => {
    const result = await sendHeld();
    if (result.sent) clearComposer();
    return result;
  }, [clearComposer, sendHeld]);

  const chipsExpanded = chipsOpen ?? messages.length === 0;
  const showTalk = !conversation?.contact && !(signedIn && conversation?.waiting === true);
  const openChips = useCallback(() => setChipsOpen(true), []);

  const toggleItem = useCallback((seq: number, open: boolean) => {
    setOverrides((current) => ({ ...current, [seq]: !open }));
  }, []);

  const closeButton = (
    <>
      <X aria-hidden="true" size={20} strokeWidth={1.5} />
      <span className="sr-only">Close chat</span>
    </>
  );

  return (
    <div className="flex h-full min-h-0 flex-col bg-paper text-ink">
      <header
        data-tone="ink"
        className="flex shrink-0 items-start justify-between gap-3 bg-ink px-4 py-3 text-paper"
      >
        <div className="min-w-0">
          <p className="m-0 font-mono text-caption uppercase tracking-[0.08em] text-sandy">
            Ebaar Homes
          </p>
          {mobile ? (
            <SheetTitle ref={titleRef} tabIndex={-1} className={TITLE}>
              Ask us anything
            </SheetTitle>
          ) : (
            <h2 id="chat-title" ref={titleRef} tabIndex={-1} className={TITLE}>
              Ask us anything
            </h2>
          )}
          <p className="m-0 font-sans text-body-sm text-mortar">
            A person from our team replies here.
          </p>
        </div>
        {mobile ? (
          <SheetClose aria-label="Close chat" className={CLOSE_BUTTON}>
            {closeButton}
          </SheetClose>
        ) : (
          <button type="button" aria-label="Close chat" className={CLOSE_BUTTON} onClick={onClose}>
            {closeButton}
          </button>
        )}
      </header>

      <p
        role="status"
        aria-live="polite"
        className="m-0 shrink-0 border-b border-mortar bg-mist px-4 py-1.5 font-mono text-caption uppercase tracking-[0.08em] text-slate"
      >
        {CONNECTION_LABEL[mode]}
      </p>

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
            aria-label="Chat messages"
            className="flex flex-col gap-4"
          >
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

              return (
                <div
                  key={item.seq}
                  data-chat-item={item.seq}
                  tabIndex={-1}
                  className={cn(
                    "flex max-w-[85%] flex-col gap-1",
                    item.kind === "visitor" ? "items-end self-end" : "items-start",
                  )}
                >
                  {item.kind === "staff" && first ? (
                    <p className={cn(LABEL, "m-0")}>{staffLabel(first)}</p>
                  ) : null}
                  {item.messages.map((message) => (
                    <p
                      key={message.id}
                      className={cn(
                        "m-0 rounded-card-sm px-3 py-2 font-sans text-body break-words whitespace-pre-wrap",
                        bubbleClass(message),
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

          {starting ? (
            <p className="m-0 font-sans text-body-sm text-slate">Opening the chat…</p>
          ) : null}

          {startError ? (
            <div className="flex flex-col items-start gap-2 rounded-card-sm border-[1.5px] border-danger bg-paper p-3">
              <p className="m-0 font-sans text-body-sm text-ink">{startError}</p>
              <Button type="button" variant="ghost" size="sm" onClick={retry}>
                Try again
              </Button>
            </div>
          ) : null}

          {starting || startError ? null : (
            <div className="flex flex-wrap items-center gap-2">
              {chipsExpanded ? (
                botAnswers.map((answer) => (
                  <QuickReplyButton
                    key={answer.id}
                    answer={answer}
                    disabled={quickBusy}
                    onSelect={chooseQuick}
                  />
                ))
              ) : botAnswers.length > 0 ? (
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  className="min-h-11"
                  onClick={openChips}
                >
                  More questions ({botAnswers.length})
                </Button>
              ) : null}
              {showTalk ? (
                <Button
                  type="button"
                  variant="dark"
                  size="sm"
                  className="min-h-11"
                  disabled={contactBusy}
                  onClick={showContact}
                >
                  Talk to a person
                </Button>
              ) : null}
            </div>
          )}

          {contactOpen ? (
            <ChatContactForm
              mode="talk"
              busy={contactBusy}
              onSubmit={contact}
              onCancel={hideContact}
            />
          ) : null}

          {held !== null ? (
            <ChatContactForm
              mode="offline"
              busy={contactBusy || sending}
              onSubmit={sendHeldWithContact}
              onSendWithoutDetails={sendHeldWithoutDetails}
              onCancel={cancelHeld}
            />
          ) : null}
        </div>
      </div>

      <div className="relative shrink-0 border-t border-mortar px-3 pt-3 pb-[calc(0.75rem_+_env(safe-area-inset-bottom))]">
        {unseenSeq !== null ? (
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
          {unseenSeq !== null ? "New message" : ""}
        </span>
        <p
          aria-live="polite"
          className={sendError ? "m-0 mb-2 font-sans text-body-sm text-danger" : "sr-only"}
        >
          {sendError ?? ""}
        </p>
        <form onSubmit={onSubmit} className="flex items-end gap-2">
          <Field className="min-w-0 flex-1">
            <FieldLabel className="sr-only">Message</FieldLabel>
            <Textarea
              ref={composerRef}
              value={body}
              maxLength={2000}
              readOnly={held !== null}
              placeholder="Write a message"
              className="max-h-[calc(5lh_+_1.25rem)] min-h-11 resize-none overflow-y-auto py-2.5"
              onChange={onChange}
              onKeyDown={onKeyDown}
            />
          </Field>
          <Button
            type="submit"
            aria-label="Send"
            className="size-11 shrink-0 px-0"
            disabled={body.trim().length === 0 || held !== null || !sessionLoaded}
            loading={sending}
          >
            <Send aria-hidden="true" size={20} strokeWidth={1.5} />
          </Button>
        </form>
        {body.length > 1800 ? (
          <p className="m-0 mt-1 text-right font-mono text-caption text-slate">
            {body.length}/2000
          </p>
        ) : null}
      </div>
    </div>
  );
}
