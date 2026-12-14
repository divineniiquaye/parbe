import { AFTER_SIGN_IN } from "./next-path";

export function authPath(path: string, options: { email?: string; next?: string } = {}): string {
  const query = new URLSearchParams();
  if (options.email) query.set("email", options.email);
  if (options.next && options.next !== AFTER_SIGN_IN) query.set("next", options.next);
  const suffix = query.toString();
  return suffix ? `${path}?${suffix}` : path;
}
