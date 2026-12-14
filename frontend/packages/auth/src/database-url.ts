/*
 * pg 8 (pg-connection-string 2.x) already treats `sslmode=prefer`, `require` and `verify-ca` as
 * `verify-full`, and prints a SECURITY WARNING to stderr once per process when it parses such a URL.
 * On Vercel that is an error-level log on every cold start of admin and web. Naming the mode it
 * already uses keeps the same TLS checks (full certificate and host verification) and drops the
 * warning. A URL that opts into libpq semantics with `uselibpqcompat` is left exactly as written.
 * Only the query string is touched, so a password can never be rewritten.
 */

const VERIFY_FULL_ALIASES = /([?&]sslmode=)(?:prefer|require|verify-ca)(?=&|#|$)/g;
const LIBPQ_COMPAT = /[?&]uselibpqcompat=/;

export function databaseUrl(value: string | undefined): string | undefined {
  if (!value) return value;
  const queryStart = value.indexOf("?", value.lastIndexOf("@") + 1);
  if (queryStart === -1) return value;
  const query = value.slice(queryStart);
  if (LIBPQ_COMPAT.test(query)) return value;
  return value.slice(0, queryStart) + query.replace(VERIFY_FULL_ALIASES, "$1verify-full");
}
