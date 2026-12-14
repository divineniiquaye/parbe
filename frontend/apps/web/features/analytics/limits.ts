/*
 * The visit beacon's size limits (`api.md` §27), shared by the browser helper and the route so the
 * two can never disagree. The client body is at most 1 KiB; the fields are the API's own limits.
 */

export const VISIT_BODY_LIMIT_BYTES = 1024;

export const VISIT_PATH_MAX = 300;
export const VISIT_REFERRER_MAX = 500;
export const VISIT_USER_AGENT_MAX = 400;

export const VISIT_TIMEOUT_MS = 2_000;
