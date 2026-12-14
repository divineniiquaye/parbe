"use client";

import { ChevronDown, ChevronUp } from "lucide-react";
import { useRouter } from "next/navigation";
import { useCallback, useTransition } from "react";

import {
  Button,
  Card,
  EmptyState,
  MonoLabel,
  Switch,
  Tabs,
  TabsList,
  TabsPanel,
  TabsTab,
  toastManager,
} from "@superhost/ui";
import type { ChatBotAnswer, ChatCannedReply } from "@superhost/validation";

import { moveBotAnswerAction, moveCannedReplyAction, toggleBotAnswerAction } from "../actions";
import type { MoveDirection } from "../catalogue";
import { BotAnswerDialog } from "./bot-answer-dialog";
import { CannedReplyDialog } from "./canned-reply-dialog";
import { DeleteCatalogueDialog } from "./delete-catalogue-dialog";

/*
 * `/chat/settings` (design-tokens.md §8.8): tabs Bot answers and Canned replies. Each is a sortable
 * list with Up/Down buttons, an active Switch on quick questions, the item counters and an edit
 * dialog; delete asks for confirmation. The API refuses more than 20 active answers or 50 replies.
 */

function BotAnswerRow({
  answer,
  ordinal,
  first,
  last,
}: {
  answer: ChatBotAnswer;
  ordinal: number;
  first: boolean;
  last: boolean;
}) {
  const router = useRouter();
  const [pending, startTransition] = useTransition();

  const toggle = useCallback(() => {
    startTransition(async () => {
      const result = await toggleBotAnswerAction(answer.id, !answer.active).catch(() => null);
      if (!result || !result.ok) {
        toastManager.add({
          title: "Could not change the quick question",
          description: result && !result.ok ? result.error : undefined,
          type: "error",
          priority: "high",
        });
        return;
      }
      router.refresh();
    });
  }, [answer.active, answer.id, router]);

  const move = useCallback(
    (direction: MoveDirection) => {
      startTransition(async () => {
        const result = await moveBotAnswerAction(answer.id, direction).catch(() => null);
        if (!result || !result.ok) {
          toastManager.add({
            title: "Could not reorder the quick question",
            description: result && !result.ok ? result.error : undefined,
            type: "error",
            priority: "high",
          });
          return;
        }
        router.refresh();
      });
    },
    [answer.id, router],
  );

  const up = useCallback(() => move("up"), [move]);
  const down = useCallback(() => move("down"), [move]);

  return (
    <li className="flex flex-col gap-3 border-b border-mortar px-4 py-4 last:border-b-0 sm:flex-row sm:items-start sm:justify-between">
      <div className="flex min-w-0 items-start gap-3">
        <MonoLabel className="w-8 shrink-0 pt-1">{String(ordinal).padStart(2, "0")}</MonoLabel>
        <div className="min-w-0">
          <p className="m-0 break-words font-sans text-body font-medium text-ink">
            {answer.question}
          </p>
          <p className="m-0 mt-1 line-clamp-2 break-words font-sans text-body-sm text-slate">
            {answer.answer}
          </p>
          <div className="mt-2 flex min-h-11 items-center gap-2">
            <Switch
              checked={answer.active}
              onCheckedChange={toggle}
              disabled={pending}
              aria-label={`Active: ${answer.question}`}
            />
            <span className="font-sans text-body-sm text-slate">
              {answer.active ? "Active" : "Inactive"}
            </span>
          </div>
        </div>
      </div>
      <div className="flex shrink-0 flex-wrap items-center gap-1 sm:justify-end">
        <Button
          type="button"
          variant="ghost"
          size="sm"
          disabled={pending || first}
          onClick={up}
          aria-label={`Move ${answer.question} up`}
        >
          <ChevronUp aria-hidden="true" size={16} strokeWidth={1.5} />
          Up
        </Button>
        <Button
          type="button"
          variant="ghost"
          size="sm"
          disabled={pending || last}
          onClick={down}
          aria-label={`Move ${answer.question} down`}
        >
          <ChevronDown aria-hidden="true" size={16} strokeWidth={1.5} />
          Down
        </Button>
        <BotAnswerDialog answer={answer} trigger="Edit" />
        <DeleteCatalogueDialog kind="bot" id={answer.id} name={answer.question} />
      </div>
    </li>
  );
}

function CannedReplyRow({
  reply,
  ordinal,
  first,
  last,
}: {
  reply: ChatCannedReply;
  ordinal: number;
  first: boolean;
  last: boolean;
}) {
  const router = useRouter();
  const [pending, startTransition] = useTransition();

  const move = useCallback(
    (direction: MoveDirection) => {
      startTransition(async () => {
        const result = await moveCannedReplyAction(reply.id, direction).catch(() => null);
        if (!result || !result.ok) {
          toastManager.add({
            title: "Could not reorder the canned reply",
            description: result && !result.ok ? result.error : undefined,
            type: "error",
            priority: "high",
          });
          return;
        }
        router.refresh();
      });
    },
    [reply.id, router],
  );

  const up = useCallback(() => move("up"), [move]);
  const down = useCallback(() => move("down"), [move]);

  return (
    <li className="flex flex-col gap-3 border-b border-mortar px-4 py-4 last:border-b-0 sm:flex-row sm:items-start sm:justify-between">
      <div className="flex min-w-0 items-start gap-3">
        <MonoLabel className="w-8 shrink-0 pt-1">{String(ordinal).padStart(2, "0")}</MonoLabel>
        <div className="min-w-0">
          <p className="m-0 break-words font-sans text-body font-medium text-ink">{reply.title}</p>
          <p className="m-0 mt-1 line-clamp-2 break-words font-sans text-body-sm text-slate">
            {reply.body}
          </p>
        </div>
      </div>
      <div className="flex shrink-0 flex-wrap items-center gap-1 sm:justify-end">
        <Button
          type="button"
          variant="ghost"
          size="sm"
          disabled={pending || first}
          onClick={up}
          aria-label={`Move ${reply.title} up`}
        >
          <ChevronUp aria-hidden="true" size={16} strokeWidth={1.5} />
          Up
        </Button>
        <Button
          type="button"
          variant="ghost"
          size="sm"
          disabled={pending || last}
          onClick={down}
          aria-label={`Move ${reply.title} down`}
        >
          <ChevronDown aria-hidden="true" size={16} strokeWidth={1.5} />
          Down
        </Button>
        <CannedReplyDialog reply={reply} trigger="Edit" />
        <DeleteCatalogueDialog kind="canned" id={reply.id} name={reply.title} />
      </div>
    </li>
  );
}

export function ChatSettings({
  botAnswers,
  cannedReplies,
}: {
  botAnswers: readonly ChatBotAnswer[];
  cannedReplies: readonly ChatCannedReply[];
}) {
  const active = botAnswers.filter((answer) => answer.active).length;

  return (
    <Tabs defaultValue="bot">
      <TabsList aria-label="Chat settings">
        <TabsTab value="bot">Bot answers</TabsTab>
        <TabsTab value="canned">Canned replies</TabsTab>
      </TabsList>

      <TabsPanel value="bot" className="mt-6 flex flex-col gap-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <MonoLabel>
            {botAnswers.length} {botAnswers.length === 1 ? "question" : "questions"} · {active} of
            20 active
          </MonoLabel>
          <BotAnswerDialog trigger="New question" />
        </div>
        {botAnswers.length === 0 ? (
          <EmptyState label="No quick questions" action={null}>
            A quick question appears under the website chat greeting. Add one so visitors can get an
            answer without waiting.
          </EmptyState>
        ) : (
          <Card size="sm" className="p-0">
            <ul className="m-0 list-none p-0">
              {botAnswers.map((answer, index) => (
                <BotAnswerRow
                  key={answer.id}
                  answer={answer}
                  ordinal={index + 1}
                  first={index === 0}
                  last={index === botAnswers.length - 1}
                />
              ))}
            </ul>
          </Card>
        )}
      </TabsPanel>

      <TabsPanel value="canned" className="mt-6 flex flex-col gap-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <MonoLabel>{cannedReplies.length} of 50 replies</MonoLabel>
          <CannedReplyDialog trigger="New reply" />
        </div>
        {cannedReplies.length === 0 ? (
          <EmptyState label="No canned replies" action={null}>
            A canned reply is a ready-made answer staff insert into the chat composer with one pick.
          </EmptyState>
        ) : (
          <Card size="sm" className="p-0">
            <ul className="m-0 list-none p-0">
              {cannedReplies.map((reply, index) => (
                <CannedReplyRow
                  key={reply.id}
                  reply={reply}
                  ordinal={index + 1}
                  first={index === 0}
                  last={index === cannedReplies.length - 1}
                />
              ))}
            </ul>
          </Card>
        )}
      </TabsPanel>
    </Tabs>
  );
}
