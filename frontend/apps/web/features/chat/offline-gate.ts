/*
 * The offline contact gate (design-tokens.md §8.6). When nobody is online, an anonymous visitor with
 * no stored contact who sends a free-text message is asked for a name and a way to reply first. The
 * gate is asked once per conversation: on the first free-text send. The message is held in the
 * composer, never lost. Quick questions, signed-in guests, a stored contact, an online team and a
 * session that has not loaded yet never see the gate. Pure: the hook performs the send a step asks for.
 */

export interface GateContext {
  sessionLoaded: boolean;
  signedIn: boolean;
  hasContact: boolean;
  staffOnline?: boolean;
  hasFreeText: boolean;
}

export function needsOfflineContact(context: GateContext): boolean {
  return (
    context.sessionLoaded &&
    !context.signedIn &&
    !context.hasContact &&
    context.staffOnline !== true &&
    !context.hasFreeText
  );
}

export interface OfflineGateState {
  held: string | null;
  dismissed: boolean;
}

export const IDLE_GATE: OfflineGateState = { held: null, dismissed: false };

export type OfflineGateEvent =
  | { type: "submit"; body: string; quick: boolean; context: GateContext }
  | { type: "without-details" }
  | { type: "saved" }
  | { type: "cancel" }
  | { type: "sent" };

export interface OfflineGateStep {
  state: OfflineGateState;
  send: string | null;
}

export function stepOfflineGate(state: OfflineGateState, event: OfflineGateEvent): OfflineGateStep {
  switch (event.type) {
    case "submit": {
      if (!event.quick && !state.dismissed && needsOfflineContact(event.context)) {
        return { state: { ...state, held: event.body }, send: null };
      }
      return { state, send: event.body };
    }
    case "without-details":
    case "saved":
      // The hold stays until the send succeeds (`sent`), so a failed send can be retried.
      return { state, send: state.held };
    case "cancel":
      return { state: { held: null, dismissed: true }, send: null };
    case "sent":
      // A free-text message went through: the gate is not asked again in this conversation.
      return { state: { held: null, dismissed: true }, send: null };
  }
}
