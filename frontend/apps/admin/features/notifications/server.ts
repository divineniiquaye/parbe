import "server-only";

/* Server-side reads for the notification pages. Client components never import this file. */
export { getPreferences, getPushPanel, listInbox } from "./queries";
