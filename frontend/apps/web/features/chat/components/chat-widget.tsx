"use client";

import { MessageCircle } from "lucide-react";
import { usePathname, useRouter } from "next/navigation";
import { useCallback, useEffect, useId, useRef, useState } from "react";

import { cn, Sheet, SheetContent } from "@superhost/ui";

import { consumeChatOpenParam, launcherOffsetClass, shouldShowChat } from "../paths";
import { useChat } from "../use-chat";
import { useIsMobile } from "../use-is-mobile";
import { useVisualViewport } from "../use-visual-viewport";
import { ChatPanel } from "./chat-panel";

const PANEL_ID = "chat-panel";

export function ChatWidget() {
  const pathname = usePathname();
  const router = useRouter();
  const mobile = useIsMobile();
  const controller = useChat();
  const launcherRef = useRef<HTMLButtonElement | null>(null);
  const linkHandledRef = useRef(false);
  const [popup, setPopup] = useState<HTMLDivElement | null>(null);
  const unreadLabelId = useId();
  const { close, open, opened, unread } = controller;
  const hidden = !shouldShowChat(pathname);

  // The mobile popup follows the visible viewport, so the keyboard never pushes the header off.
  useVisualViewport(popup, opened && mobile);

  const closePanel = useCallback(() => {
    close();
    requestAnimationFrame(() => launcherRef.current?.focus());
  }, [close]);

  const toggle = useCallback(() => {
    if (opened) closePanel();
    else void open();
  }, [opened, closePanel, open]);

  const onSheetOpenChange = useCallback(
    (next: boolean) => {
      if (!next) closePanel();
    },
    [closePanel],
  );

  useEffect(() => {
    if (hidden) close();
  }, [hidden, close]);

  useEffect(() => {
    if (linkHandledRef.current || hidden) return;
    const requested = consumeChatOpenParam(window.location.search);
    if (!requested.open) return;
    linkHandledRef.current = true;
    router.replace(`${window.location.pathname}${requested.search}${window.location.hash}`, {
      scroll: false,
    });
    void open();
  }, [hidden, open, router]);

  useEffect(() => {
    if (!opened || mobile || hidden) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") closePanel();
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [opened, mobile, hidden, closePanel]);

  if (hidden) return null;

  return (
    <>
      <button
        ref={launcherRef}
        type="button"
        aria-label="Chat with Ebaar Homes"
        aria-expanded={opened}
        aria-controls={PANEL_ID}
        aria-describedby={unread ? unreadLabelId : undefined}
        onClick={toggle}
        className={cn(
          "fixed right-4 z-40 inline-flex size-14 cursor-pointer items-center justify-center rounded-full bg-ink text-paper transition-colors hover:bg-umber motion-reduce:transition-none",
          "focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-sandy",
          "md:h-14 md:w-auto md:gap-2 md:px-5",
          launcherOffsetClass(pathname),
        )}
      >
        <MessageCircle aria-hidden="true" size={24} strokeWidth={1.5} />
        <span className="hidden font-mono text-body-sm uppercase tracking-[0.08em] md:inline">
          Chat
        </span>
        {unread ? (
          <span
            aria-hidden="true"
            className="absolute -top-0.5 -right-0.5 size-3 rounded-full bg-clay"
          />
        ) : null}
      </button>
      {unread ? (
        <span id={unreadLabelId} className="sr-only">
          New reply
        </span>
      ) : null}

      {opened && mobile ? (
        <Sheet open onOpenChange={onSheetOpenChange}>
          <SheetContent
            ref={setPopup}
            id={PANEL_ID}
            side="bottom"
            className="inset-0 h-dvh max-h-dvh w-full overflow-hidden rounded-none border-0 p-0 [&>button.absolute]:hidden"
          >
            <ChatPanel controller={controller} mobile onClose={closePanel} />
          </SheetContent>
        </Sheet>
      ) : null}

      {opened && !mobile ? (
        <div
          id={PANEL_ID}
          role="dialog"
          aria-modal="false"
          aria-labelledby="chat-title"
          className="fixed right-4 bottom-4 z-50 flex h-[min(600px,calc(100dvh_-_2rem))] w-[380px] flex-col overflow-hidden rounded-card border-[1.5px] border-ink bg-paper text-ink"
        >
          <ChatPanel controller={controller} mobile={false} onClose={closePanel} />
        </div>
      ) : null}
    </>
  );
}
