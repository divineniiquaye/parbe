/*
 * The sentences the chat screens show for api.md §23.3 refusals. Pure on purpose: the server
 * actions pass the API envelope in, and the node tests pin the exact 422 wording without a server.
 */

export interface ChatApiFailure {
  status: number;
  code: string;
  rule?: string;
  message?: string;
}

export const CONVERSATION_CLOSED = "This conversation is closed. Reopen it to reply.";

const RULE_MESSAGE: Record<string, string> = {
  conversation_closed: CONVERSATION_CLOSED,
  invalid_transition: "That change does not apply to this conversation.",
  too_many_answers: "Only 20 quick questions can be active at once.",
  too_many_replies: "There is a limit of 50 canned replies.",
};

export function describeChatError(failure: ChatApiFailure): string {
  const mapped = failure.rule ? RULE_MESSAGE[failure.rule] : undefined;
  if (mapped) return mapped;
  if (failure.status === 403) return "Your role cannot do that.";
  if (failure.status === 404) {
    return "That conversation no longer exists or is not visible to you.";
  }
  if (failure.status === 409) return "The visitor already has an open conversation.";
  if (failure.status === 429) {
    return failure.message?.trim() || "Too many requests. Try again shortly.";
  }
  if (failure.status === 400) return "Check the highlighted fields.";
  return "Something went wrong. Try again.";
}
