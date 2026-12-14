/*
 * The unread count shared by the bell and the notifications page on the same screen. A read on one of
 * them publishes the count the API returned; the other one shows it at once instead of waiting for its
 * next poll. Only a count travels: the rows stay with the component that owns them.
 */

const EVENT = "ebaar-notifications-unread";

export function publishUnread(count: number): void {
  window.dispatchEvent(new CustomEvent<number>(EVENT, { detail: count }));
}

export function subscribeUnread(listener: (count: number) => void): () => void {
  const onEvent = (event: Event) => {
    if (event instanceof CustomEvent && typeof event.detail === "number") listener(event.detail);
  };
  window.addEventListener(EVENT, onEvent);
  return () => window.removeEventListener(EVENT, onEvent);
}
