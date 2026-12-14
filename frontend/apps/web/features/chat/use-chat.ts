"use client";

import { useCallback, useEffect, useRef, useState } from "react";

import type {
  ChatBotAnswerChip,
  ChatContactValues,
  ChatMessage,
  VisitorConversation,
} from "@superhost/validation";

import {
  markChatRead,
  pollChatConversation,
  requestChatTicket,
  sendChatContact,
  sendChatMessage,
  sendChatQuickReply,
  startChatSession,
} from "./actions";
import {
  arrivalReadSeq,
  hasFreeTextVisitorMessage,
  latestSeq,
  mergeChatMessages,
} from "./messages";
import { IDLE_GATE, type OfflineGateState, stepOfflineGate } from "./offline-gate";
import { ChatSocketClient } from "./socket";
import type { ChatConnectionMode, ChatServerFrame } from "./types";

/*
 * The widget's one state machine (design-tokens.md §8.6, api.md §24). All writes are server
 * actions; the socket is push-only and closes with the panel. Polling runs only while the panel is
 * open (5 s visible, 30 s hidden) and stops when it closes.
 *
 * Read receipts: a staff or bot reply is marked read only when the reader is at the bottom of the
 * log (the panel reports this through `reportView`) or taps the pill, and the tab is visible.
 */

const VISIBLE_POLL_MS = 5000;
const HIDDEN_POLL_MS = 30000;

function currentPage(): string {
  return window.location.pathname.slice(0, 300);
}

function sendFailure(code: string): string {
  return code === "RATE_LIMITED"
    ? "You are sending messages quickly. Try again in a minute."
    : "Could not send. Check your connection and try again.";
}

export interface ContactResult {
  ok: boolean;
  error?: string;
  fields?: Record<string, string>;
  sent?: boolean;
}

export interface ChatController {
  opened: boolean;
  starting: boolean;
  startError: string | null;
  greeting: string;
  botAnswers: ChatBotAnswerChip[];
  signedIn: boolean;
  sessionLoaded: boolean;
  staffOnline: boolean;
  conversation: VisitorConversation | null;
  messages: ChatMessage[];
  held: string | null;
  mode: ChatConnectionMode;
  unread: boolean;
  sending: boolean;
  quickBusy: boolean;
  sendError: string | null;
  contactOpen: boolean;
  contactBusy: boolean;
  open: () => Promise<void>;
  close: () => void;
  retry: () => Promise<void>;
  submitFree: (body: string) => Promise<boolean>;
  sendHeld: (values?: Partial<ChatContactValues>) => Promise<ContactResult>;
  cancelHeld: () => void;
  quickReply: (botAnswerId: string) => Promise<void>;
  showContact: () => void;
  hideContact: () => void;
  contact: (values: Partial<ChatContactValues>) => Promise<ContactResult>;
  reportView: (atBottom: boolean) => void;
  markSeen: (seq: number) => void;
}

export function useChat(): ChatController {
  const [opened, setOpened] = useState(false);
  const [starting, setStarting] = useState(false);
  const [startError, setStartError] = useState<string | null>(null);
  const [greeting, setGreeting] = useState("");
  const [botAnswers, setBotAnswers] = useState<ChatBotAnswerChip[]>([]);
  const [signedIn, setSignedIn] = useState(false);
  const [sessionLoaded, setSessionLoaded] = useState(false);
  const [staffOnline, setStaffOnline] = useState(false);
  const [conversation, setConversation] = useState<VisitorConversation | null>(null);
  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [mode, setMode] = useState<ChatConnectionMode>("connecting");
  const [socketAvailable, setSocketAvailable] = useState(false);
  const [unread, setUnread] = useState(false);
  const [sending, setSending] = useState(false);
  const [quickBusy, setQuickBusy] = useState(false);
  const [sendError, setSendError] = useState<string | null>(null);
  const [contactOpen, setContactOpen] = useState(false);
  const [contactBusy, setContactBusy] = useState(false);
  const [gate, setGate] = useState<OfflineGateState>(IDLE_GATE);

  const lastSeqRef = useRef(0);
  const readSeqRef = useRef(0);
  const conversationRef = useRef<VisitorConversation | null>(null);
  const sendingRef = useRef(false);
  const quickRef = useRef(false);
  const contactBusyRef = useRef(false);
  const openingRef = useRef(false);
  const pendingSendRef = useRef<{ body: string; clientId: string } | null>(null);
  const atBottomRef = useRef(true);
  const gateRef = useRef<OfflineGateState>(IDLE_GATE);

  const updateGate = useCallback((next: OfflineGateState) => {
    gateRef.current = next;
    setGate(next);
  }, []);

  const applyConversation = useCallback(
    (next: VisitorConversation | null) => {
      if (!next) {
        conversationRef.current = null;
        setConversation(null);
        setMessages([]);
        lastSeqRef.current = 0;
        readSeqRef.current = 0;
        return;
      }
      const previousId = conversationRef.current?.id;
      if (previousId && previousId !== next.id) {
        lastSeqRef.current = 0;
        readSeqRef.current = 0;
        setMessages([]);
        updateGate(IDLE_GATE);
      }
      conversationRef.current = next;
      setConversation(next);
      setMessages((current) => {
        const base = previousId && previousId !== next.id ? [] : current;
        const merged = mergeChatMessages(base, next.messages);
        lastSeqRef.current = Math.max(lastSeqRef.current, next.lastSeq, latestSeq(merged));
        return merged;
      });
    },
    [updateGate],
  );

  const markRead = useCallback((seq: number) => {
    if (seq <= readSeqRef.current) return;
    readSeqRef.current = seq;
    void markChatRead({ seq }).catch(() => {
      // A read receipt is best-effort; the next message or panel open retries it.
      readSeqRef.current = Math.min(readSeqRef.current, seq - 1);
    });
  }, []);

  const acknowledge = useCallback(() => {
    if (document.hidden) return;
    setUnread(false);
    markRead(lastSeqRef.current);
  }, [markRead]);

  const receive = useCallback(
    (arrivals: readonly ChatMessage[]) => {
      if (arrivals.length === 0) return;
      const hidden = document.hidden;
      if (hidden && arrivals.some((m) => m.authorKind === "staff" || m.authorKind === "bot")) {
        setUnread(true);
      }
      const seq = arrivalReadSeq(arrivals, { hidden, inView: atBottomRef.current });
      if (seq !== null) markRead(seq);
    },
    [markRead],
  );

  const pollOnce = useCallback(async () => {
    try {
      const result = await pollChatConversation({ afterSeq: lastSeqRef.current });
      if (!result.ok) return;
      const before = lastSeqRef.current;
      setStaffOnline(result.data.staffOnline === true);
      applyConversation(result.data.conversation);
      receive(result.data.conversation?.messages.filter((m) => m.seq > before) ?? []);
    } catch {
      // A transient server-action failure: the next poll tick retries.
    }
  }, [applyConversation, receive]);

  const onFrame = useCallback(
    (frame: ChatServerFrame) => {
      if (frame.type === "message") {
        const message = frame.message;
        setMessages((current) => {
          const merged = mergeChatMessages(current, [message]);
          lastSeqRef.current = Math.max(lastSeqRef.current, latestSeq(merged));
          return merged;
        });
        receive([message]);
        return;
      }
      if (frame.type === "conversation") {
        const current = conversationRef.current;
        const sameConversation = current?.id === frame.conversation.id;
        if (!sameConversation) {
          lastSeqRef.current = 0;
          readSeqRef.current = 0;
          updateGate(IDLE_GATE);
        }
        const next: VisitorConversation = {
          id: frame.conversation.id,
          status: frame.conversation.status,
          contact: frame.conversation.contact,
          waiting: frame.conversation.waiting,
          lastSeq: frame.conversation.lastSeq,
          messages: sameConversation && current ? current.messages : [],
        };
        conversationRef.current = next;
        setConversation(next);
        if (!sameConversation) setMessages([]);
        if (frame.conversation.lastSeq > lastSeqRef.current) {
          // A conversation event can outrun its message frames; read the gap by seq.
          void pollOnce();
        }
      }
    },
    [pollOnce, receive, updateGate],
  );

  const open = useCallback(async () => {
    if (openingRef.current) return;
    openingRef.current = true;
    atBottomRef.current = true;
    setOpened(true);
    setStarting(true);
    setStartError(null);
    setSendError(null);
    setUnread(false);
    setMode("connecting");
    setSessionLoaded(false);
    const result = await startChatSession({ page: currentPage() }).catch(() => null);
    openingRef.current = false;
    setStarting(false);
    if (!result) {
      setStartError("Could not open the chat. Check your connection and try again.");
      setMode("polling");
      setSocketAvailable(false);
      return;
    }
    if (!result.ok) {
      setStartError(result.error.message);
      setMode("polling");
      setSocketAvailable(false);
      return;
    }
    setGreeting(result.data.greeting);
    setBotAnswers(result.data.botAnswers);
    setSignedIn(result.data.signedIn);
    setStaffOnline(result.data.staffOnline === true);
    setSocketAvailable(result.data.socket.available);
    setMode(result.data.socket.available ? "connecting" : "polling");
    setSessionLoaded(true);
    applyConversation(result.data.conversation);
  }, [applyConversation]);

  const close = useCallback(() => {
    setOpened(false);
    setContactOpen(false);
    // The held message goes with the panel; the answer to the gate is kept for this conversation.
    updateGate({ ...gateRef.current, held: null });
    setSendError(null);
  }, [updateGate]);

  const retry = useCallback(async () => {
    await open();
  }, [open]);

  const send = useCallback(
    async (raw: string): Promise<boolean> => {
      const body = raw.trim();
      if (!body || sendingRef.current) return false;
      sendingRef.current = true;
      setSending(true);
      setSendError(null);
      const pending = pendingSendRef.current;
      const clientId = pending && pending.body === body ? pending.clientId : crypto.randomUUID();
      pendingSendRef.current = { body, clientId };
      const result = await sendChatMessage({ clientId, body, page: currentPage() }).catch(
        () => null,
      );
      sendingRef.current = false;
      setSending(false);
      if (!result || !result.ok) {
        setSendError(sendFailure(result?.error.code ?? "network"));
        return false;
      }
      pendingSendRef.current = null;
      applyConversation(result.data.conversation);
      return true;
    },
    [applyConversation],
  );

  const submitFree = useCallback(
    async (raw: string): Promise<boolean> => {
      const body = raw.trim();
      // Nothing is sent before the session has loaded: until then the visitor is not known.
      if (!body || !sessionLoaded) return false;
      const step = stepOfflineGate(gateRef.current, {
        type: "submit",
        body,
        quick: false,
        context: {
          sessionLoaded,
          signedIn,
          hasContact: Boolean(conversationRef.current?.contact),
          staffOnline,
          hasFreeText: hasFreeTextVisitorMessage(messages),
        },
      });
      if (step.send === null) {
        // Held: the same clientId is used when the held message is finally sent.
        const pending = pendingSendRef.current;
        pendingSendRef.current =
          pending && pending.body === body ? pending : { body, clientId: crypto.randomUUID() };
        setContactOpen(false);
        setSendError(null);
        updateGate(step.state);
        return false;
      }
      const sent = await send(step.send);
      if (sent) updateGate(stepOfflineGate(gateRef.current, { type: "sent" }).state);
      return sent;
    },
    [messages, send, sessionLoaded, signedIn, staffOnline, updateGate],
  );

  const quickReply = useCallback(
    async (botAnswerId: string) => {
      if (quickRef.current) return;
      quickRef.current = true;
      setQuickBusy(true);
      setSendError(null);
      const result = await sendChatQuickReply({
        botAnswerId,
        clientId: crypto.randomUUID(),
        page: currentPage(),
      }).catch(() => null);
      quickRef.current = false;
      setQuickBusy(false);
      if (!result || !result.ok) {
        setSendError(sendFailure(result?.error.code ?? "network"));
        return;
      }
      applyConversation(result.data.conversation);
    },
    [applyConversation],
  );

  const contact = useCallback(
    async (values: Partial<ChatContactValues>): Promise<ContactResult> => {
      if (contactBusyRef.current) return { ok: false, error: "Wait a moment." };
      contactBusyRef.current = true;
      setContactBusy(true);
      const result = await sendChatContact(values).catch(() => null);
      contactBusyRef.current = false;
      setContactBusy(false);
      if (!result) {
        return { ok: false, error: "Could not send. Check your connection and try again." };
      }
      if (!result.ok) {
        return { ok: false, error: result.error.message, fields: result.error.fields };
      }
      setContactOpen(false);
      applyConversation(result.data.conversation);
      return { ok: true };
    },
    [applyConversation],
  );

  const sendHeld = useCallback(
    async (values?: Partial<ChatContactValues>): Promise<ContactResult> => {
      // Both events yield the held body; a retry after the contact is saved does not save it again,
      // so no second "asked to talk to a person" line is written.
      const step = stepOfflineGate(gateRef.current, { type: values ? "saved" : "without-details" });
      if (step.send === null) return { ok: false };
      if (values && !conversationRef.current?.contact) {
        const saved = await contact(values);
        if (!saved.ok) return saved;
      }
      const sent = await send(step.send);
      if (!sent) return { ok: false };
      updateGate(stepOfflineGate(gateRef.current, { type: "sent" }).state);
      return { ok: true, sent: true };
    },
    [contact, send, updateGate],
  );

  const cancelHeld = useCallback(() => {
    updateGate(stepOfflineGate(gateRef.current, { type: "cancel" }).state);
  }, [updateGate]);

  const showContact = useCallback(() => {
    setSendError(null);
    updateGate({ ...gateRef.current, held: null });
    if (signedIn) {
      // Nothing to fill in: their verified contact details are already on the account.
      void (async () => {
        if (contactBusyRef.current) return;
        contactBusyRef.current = true;
        setContactBusy(true);
        const result = await sendChatContact({}).catch(() => null);
        contactBusyRef.current = false;
        setContactBusy(false);
        if (result?.ok) applyConversation(result.data.conversation);
        else
          setSendError(
            result?.error.message ?? "Could not send. Check your connection and try again.",
          );
      })();
      return;
    }
    setContactOpen(true);
  }, [applyConversation, signedIn, updateGate]);

  const hideContact = useCallback(() => setContactOpen(false), []);

  const reportView = useCallback(
    (atBottom: boolean) => {
      atBottomRef.current = atBottom;
      if (atBottom) acknowledge();
    },
    [acknowledge],
  );

  const markSeen = useCallback(
    (seq: number) => {
      if (document.hidden) return;
      markRead(seq);
    },
    [markRead],
  );

  // The socket exists only while the panel is open (AGENTS.md §2.8). Its URL and ticket come
  // from the server action; no API address is configured in the browser.
  useEffect(() => {
    if (!opened || !socketAvailable) return;
    const client = new ChatSocketClient({
      requestTicket: async () => {
        const result = await requestChatTicket();
        return result.ok ? result.data : null;
      },
      createSocket: (url) => {
        const socket = new WebSocket(url);
        return {
          send: (data) => socket.send(data),
          close: (code, reason) => socket.close(code, reason),
          onOpen: (handler) => {
            socket.addEventListener("open", () => handler());
          },
          onMessage: (handler) => {
            socket.addEventListener("message", (event) => {
              if (typeof event.data === "string") handler(event.data);
            });
          },
          onClose: (handler) => {
            socket.addEventListener("close", (event) => handler(event.code));
          },
          onError: (handler) => {
            socket.addEventListener("error", () => handler());
          },
        };
      },
      getAfterSeq: () => lastSeqRef.current,
      onFrame,
      onMode: setMode,
    });
    client.start();
    return () => client.stop();
  }, [opened, socketAvailable, onFrame]);

  // The polling fallback: 5 s while visible, 30 s hidden, never while closed or live.
  useEffect(() => {
    if (!opened || mode !== "polling") return;
    let cancelled = false;
    let timer: ReturnType<typeof setTimeout> | null = null;

    const tick = async () => {
      if (cancelled) return;
      await pollOnce();
      if (cancelled) return;
      timer = setTimeout(tick, document.hidden ? HIDDEN_POLL_MS : VISIBLE_POLL_MS);
    };
    const onVisibility = () => {
      if (document.visibilityState !== "visible") return;
      if (timer) clearTimeout(timer);
      void tick();
    };

    timer = setTimeout(tick, document.hidden ? HIDDEN_POLL_MS : VISIBLE_POLL_MS);
    document.addEventListener("visibilitychange", onVisibility);
    return () => {
      cancelled = true;
      if (timer) clearTimeout(timer);
      document.removeEventListener("visibilitychange", onVisibility);
    };
  }, [opened, mode, pollOnce]);

  // Returning to a visible tab reads the newest message only when the reader is at the bottom.
  useEffect(() => {
    if (!opened) return;
    const onVisibility = () => {
      if (document.visibilityState !== "visible" || !atBottomRef.current) return;
      acknowledge();
    };
    document.addEventListener("visibilitychange", onVisibility);
    return () => document.removeEventListener("visibilitychange", onVisibility);
  }, [opened, acknowledge]);

  return {
    opened,
    starting,
    startError,
    greeting,
    botAnswers,
    signedIn,
    sessionLoaded,
    staffOnline,
    conversation,
    messages,
    held: gate.held,
    mode,
    unread,
    sending,
    quickBusy,
    sendError,
    contactOpen,
    contactBusy,
    open,
    close,
    retry,
    submitFree,
    sendHeld,
    cancelHeld,
    quickReply,
    showContact,
    hideContact,
    contact,
    reportView,
    markSeen,
  };
}
