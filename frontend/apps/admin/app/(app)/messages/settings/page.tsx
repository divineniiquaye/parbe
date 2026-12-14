import type { Metadata } from "next";

import { ChatSettings } from "@/features/chat";
import { listBotAnswers, listCannedReplies } from "@/features/chat/server";
import { canOpenInbox } from "@/features/messages";
import { ForbiddenState, PageHeader } from "@/features/shell";
import { getOrgContext } from "@/lib/org";

export const metadata: Metadata = { title: "Messages settings" };

const CRUMBS = [{ label: "Messages", href: "/messages" }];

export default async function MessagesSettingsPage() {
  const context = await getOrgContext();
  if (!canOpenInbox(context.role)) {
    return (
      <>
        <PageHeader title="Messages settings" />
        <ForbiddenState what="messages settings" />
      </>
    );
  }

  const [botAnswers, cannedReplies] = await Promise.all([listBotAnswers(), listCannedReplies()]);

  return (
    <>
      <PageHeader crumbs={CRUMBS} title="Messages settings" />
      <ChatSettings botAnswers={botAnswers} cannedReplies={cannedReplies} />
    </>
  );
}
