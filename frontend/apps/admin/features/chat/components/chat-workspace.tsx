"use client";

import { useRouter } from "next/navigation";
import { type ReactNode, useCallback, useEffect, useRef, useState } from "react";

import type { StaffRole } from "@/lib/roles";
import { Card, cn, EmptyState, toastManager } from "@superhost/ui";
import type {
  ChatCannedReply,
  ChatMessage,
  ChatSummary,
  StaffChatConversation,
} from "@superhost/validation";

import {
  closeChatConversationAction,
  pollChatConversationAction,
  pollChatSummaryAction,
  reopenChatConversationAction,
  requestChatTicketAction,
  sendChatMessageAction,
} from "../actions";
import { CONVERSATION_CLOSED } from "../errors";
import { latestSeq, mergeChatMessages } from "../messages";
import { ChatSocketClient } from "../socket";
import {
  CHAT_SUMMARY_EVENT,
  type ChatConnectionMode,
  type ChatTab,
  type StaffChatServerFrame,
} from "../types";
import { useSinglePane } from "../use-single-pane";
import { useVisualViewport } from "../use-visual-viewport";
import type { SendResult } from "./chat-composer";
import { ChatThread } from "./chat-thread";

/*
 * The inbox workspace (design-tokens.md §8.8). It owns the one push-only staff socket, the 15-second
 * summary poll and the open conversation's 5-second polling fallback (api.md §24.3), and passes the
 * thread to ChatThread. The list arrives server-rendered as `children`; socket frames trigger a
 * throttled router refresh so previews, tabs and the sidebar pill follow without a browser API call.
 */

const DETAIL_POLL_MS = 5000;
const SUMMARY_POLL_MS = 15000;
const REFRESH_THROTTLE_MS = 1500;

export function ChatWorkspace({
  role,
  status,
  summary,
  conversation,
  messages,
  cannedReplies,
  children,
}: {
  role: StaffRole;
  status: ChatTab;
  summary: ChatSummary;
  conversation: StaffChatConversation | null;
  messages: ChatMessage[];
  cannedReplies: readonly ChatCannedReply[];
  children: ReactNode;
}) {
  const router = useRouter();
  const [thread, setThread] = useState<StaffChatConversation | null>(conversation);
  const [threadMessages, setThreadMessages] = useState<ChatMessage[]>(messages);
  const [mode, setMode] = useState<ChatConnectionMode>("connecting");
  const [busy, setBusy] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);
  const [threadEl, setThreadEl] = useState<HTMLElement | null>(null);
  // Below 1024 px the thread is a full screen that follows the visual viewport, so the on-screen
  // keyboard never covers the composer (design-tokens.md §8.8).
  const singlePane = useSinglePane();
  useVisualViewport(threadEl, singlePane && thread !== null);

  const threadId = thread?.id ?? null;
  const lastSeqRef = useRef(latestSeq(messages));
  const threadIdRef = useRef<string | null>(conversation?.id ?? null);
  const socketRef = useRef<ChatSocketClient | null>(null);
  const summaryRef = useRef({ waiting: summary.waiting, open: summary.open });
  const lastRefreshRef = useRef(0);
  const pendingSendRef = useRef<{ body: string; clientId: string } | null>(null);

  useEffect(() => {
    threadIdRef.current = thread?.id ?? null;
  }, [thread?.id]);

  const scheduleRefresh = useCallback(() => {
    const now = Date.now();
    if (now - lastRefreshRef.current < REFRESH_THROTTLE_MS) return;
    lastRefreshRef.current = now;
    router.refresh();
  }, [router]);

  const adoptSummary = useCallback(
    (waiting: number, open: number) => {
      const previous = summaryRef.current;
      summaryRef.current = { waiting, open };
      window.dispatchEvent(new CustomEvent(CHAT_SUMMARY_EVENT, { detail: { waiting, open } }));
      if (previous.waiting !== waiting || previous.open !== open) scheduleRefresh();
    },
    [scheduleRefresh],
  );

  const handleFrame = useCallback(
    (frame: StaffChatServerFrame) => {
      if (frame.type === "message") {
        if (frame.conversationId === threadIdRef.current) {
          setThreadMessages((current) => {
            const merged = mergeChatMessages(current, [frame.message]);
            lastSeqRef.current = Math.max(lastSeqRef.current, latestSeq(merged));
            return merged;
          });
        }
        scheduleRefresh();
        return;
      }
      if (frame.type === "conversation") {
        if (frame.conversation.id === threadIdRef.current) {
          setThread(frame.conversation);
        }
        scheduleRefresh();
        return;
      }
      if (frame.type === "summary") {
        adoptSummary(frame.waiting, frame.open);
        scheduleRefresh();
      }
    },
    [adoptSummary, scheduleRefresh],
  );

  // The frame handler lives in a ref, so a new thread never reopens the socket (AGENTS.md §2.8:
  // exactly one socket while the inbox is open).
  const handleFrameRef = useRef(handleFrame);
  useEffect(() => {
    handleFrameRef.current = handleFrame;
  }, [handleFrame]);

  // The socket exists only while the inbox is open; its ticket and URL come from server actions.
  useEffect(() => {
    const client = new ChatSocketClient({
      requestTicket: async () => {
        const result = await requestChatTicketAction().catch(() => null);
        return result?.ok ? result.data : null;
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
      getWatch: () => {
        const id = threadIdRef.current;
        return id ? { conversationId: id, afterSeq: lastSeqRef.current } : null;
      },
      onFrame: (frame) => handleFrameRef.current(frame),
      onMode: setMode,
    });
    socketRef.current = client;
    client.start();
    return () => {
      client.stop();
      socketRef.current = null;
    };
  }, []);

  // Watch the open conversation, and stop message delivery when there is none.
  useEffect(() => {
    const client = socketRef.current;
    if (!client) return;
    if (threadId) client.watch(threadId, lastSeqRef.current);
    else client.unwatch();
  }, [threadId]);

  // The 15-second summary poll keeps the list's counts and the sidebar pill current even when the
  // socket falls back to polling. A changed pair refreshes the server-rendered list.
  useEffect(() => {
    let cancelled = false;
    let timer: ReturnType<typeof setTimeout> | null = null;
    const tick = async () => {
      const result = await pollChatSummaryAction().catch(() => null);
      if (cancelled) return;
      if (result?.ok) adoptSummary(result.data.waiting, result.data.open);
      timer = setTimeout(tick, SUMMARY_POLL_MS);
    };
    timer = setTimeout(tick, SUMMARY_POLL_MS);
    return () => {
      cancelled = true;
      if (timer !== null) clearTimeout(timer);
    };
  }, [adoptSummary]);

  // The open conversation's 5-second poll runs only in the polling fallback (api.md §24.3).
  useEffect(() => {
    if (mode !== "polling" || !threadId) return;
    let cancelled = false;
    let timer: ReturnType<typeof setTimeout> | null = null;
    const id = threadId;
    const tick = async () => {
      const result = await pollChatConversationAction(id, lastSeqRef.current).catch(() => null);
      if (cancelled) return;
      if (result?.ok) {
        setThread(result.data.conversation);
        setThreadMessages((current) => {
          const merged = mergeChatMessages(current, result.data.messages);
          lastSeqRef.current = Math.max(lastSeqRef.current, latestSeq(result.data.messages));
          return merged;
        });
      }
      timer = setTimeout(tick, DETAIL_POLL_MS);
    };
    timer = setTimeout(tick, DETAIL_POLL_MS);
    return () => {
      cancelled = true;
      if (timer !== null) clearTimeout(timer);
    };
  }, [mode, threadId]);

  const send = useCallback(
    async (body: string): Promise<SendResult> => {
      const id = threadIdRef.current;
      if (!id) return { ok: false, error: "Open a conversation first." };
      setActionError(null);
      const pending = pendingSendRef.current;
      const clientId = pending?.body === body ? pending.clientId : crypto.randomUUID();
      pendingSendRef.current = { body, clientId };
      const result = await sendChatMessageAction({ conversationId: id, clientId, body }).catch(
        () => null,
      );
      if (!result) {
        return { ok: false, error: "Could not send. Check your connection and try again." };
      }
      if (!result.ok) {
        if (result.error === CONVERSATION_CLOSED) {
          setThread((current) => (current ? { ...current, status: "closed" } : current));
          scheduleRefresh();
        }
        return { ok: false, error: result.error };
      }
      pendingSendRef.current = null;
      setThread(result.data.conversation);
      setThreadMessages((current) => {
        const merged = mergeChatMessages(current, [result.data.message]);
        lastSeqRef.current = Math.max(lastSeqRef.current, latestSeq(merged));
        return merged;
      });
      scheduleRefresh();
      return { ok: true };
    },
    [scheduleRefresh],
  );

  const close = useCallback(() => {
    const id = threadIdRef.current;
    if (!id || busy) return;
    setBusy(true);
    setActionError(null);
    void closeChatConversationAction(id)
      .catch(() => null)
      .then((result) => {
        setBusy(false);
        if (!result) {
          setActionError("Could not close the conversation. Try again.");
          return;
        }
        if (!result.ok) {
          setActionError(result.error);
          return;
        }
        setThread(result.data);
        toastManager.add({ title: "Conversation closed", type: "success" });
        scheduleRefresh();
      });
  }, [busy, scheduleRefresh]);

  const reopen = useCallback(() => {
    const id = threadIdRef.current;
    if (!id || busy) return;
    setBusy(true);
    setActionError(null);
    void reopenChatConversationAction(id)
      .catch(() => null)
      .then((result) => {
        setBusy(false);
        if (!result) {
          setActionError("Could not reopen the conversation. Try again.");
          return;
        }
        if (!result.ok) {
          setActionError(result.error);
          return;
        }
        setThread(result.data);
        toastManager.add({ title: "Conversation reopened", type: "success" });
        scheduleRefresh();
      });
  }, [busy, scheduleRefresh]);

  const hasThread = thread !== null;

  return (
    <div className="grid gap-4 h-[calc(100dvh-14rem)] min-h-[26rem] min-[1024px]:grid-cols-[340px_minmax(0,1fr)]">
      <Card
        as="section"
        aria-label="Conversations"
        size="sm"
        className={cn(
          "min-h-0 flex-col overflow-hidden p-0",
          hasThread ? "hidden min-[1024px]:flex" : "flex",
        )}
      >
        {children}
      </Card>

      <Card
        as="section"
        ref={setThreadEl}
        aria-label="Conversation"
        size="sm"
        className={cn(
          "min-h-0 flex-col overflow-hidden p-0",
          hasThread
            ? "flex max-[1024px]:fixed max-[1024px]:inset-0 max-[1024px]:z-40 max-[1024px]:rounded-none"
            : "hidden min-[1024px]:flex",
        )}
      >
        {thread ? (
          <ChatThread
            key={thread.id}
            role={role}
            conversation={thread}
            messages={threadMessages}
            mode={mode}
            cannedReplies={cannedReplies}
            backHref={`/messages?status=${status}`}
            busy={busy}
            error={actionError}
            onSend={send}
            onClose={close}
            onReopen={reopen}
          />
        ) : (
          <div className="flex h-full items-center justify-center p-6">
            <EmptyState label="Chat" action={null} className="w-full max-w-md">
              Select a conversation from the list to read it and reply.
            </EmptyState>
          </div>
        )}
      </Card>
    </div>
  );
}
