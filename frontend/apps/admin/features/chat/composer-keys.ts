/*
 * The reply composer's key rule (design-tokens.md §8.6, §8.8). Enter sends, Shift+Enter adds a line,
 * and an IME-composing Enter belongs to the input method, so it neither sends nor is prevented. A
 * body that is empty or only whitespace never sends. Pure, so the rule is unit-tested without a DOM.
 */

const IME_KEY_CODE = 229;

export interface ComposerKeyEvent {
  key: string;
  shiftKey: boolean;
  isComposing: boolean;
  keyCode?: number;
}

export interface ComposerKeyDecision {
  preventDefault: boolean;
  send: boolean;
}

const NOTHING: ComposerKeyDecision = { preventDefault: false, send: false };

export function canSend(body: string): boolean {
  return body.trim().length > 0;
}

export function composerKeyDecision(event: ComposerKeyEvent, body: string): ComposerKeyDecision {
  if (event.key !== "Enter") return NOTHING;
  if (event.isComposing || event.keyCode === IME_KEY_CODE) return NOTHING;
  if (event.shiftKey) return NOTHING;
  return { preventDefault: true, send: canSend(body) };
}
