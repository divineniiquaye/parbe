/*
 * `@superhost/auth`: the one Better Auth configuration, its cookie names, the same-origin web proxy
 * and one-time-code delivery (development-plan §13.3). Server code only: the admin mounts the
 * handler, the web builds an instance for `getSession`/`getToken`, and the browser never imports
 * this package.
 */

export type { AuthEnv } from "./env.ts";
export { listValue } from "./env.ts";
export { isPlaceholderEmail, placeholderEmail } from "./placeholder.ts";
export {
  type OneTimeCodePurpose,
  type OneTimeCodeRequest,
  sendOneTimeCode,
} from "./one-time-code.ts";
export { legacyCookieCleanup, sessionCookieConfig, sessionCookieName } from "./cookies.ts";
export { authOptions, createAuth } from "./options.ts";
export { deviceTrust } from "./device-trust.ts";
export {
  type CallerSession,
  type OwnSession,
  type SessionAccess,
  type SessionError,
  type SessionsResult,
  type StoredSession,
  createSessionAccess,
  listOwnSessions,
  parseUserAgent,
  revokeAllOwnSessions,
  revokeOwnSession,
} from "./sessions.ts";
export { forwardAuthRequest, proxyAuthRequest, tokensMatch } from "./proxy.ts";
