/*
 * The OneSignal part of sign-out (providers.md §11.5). Sign-out never waits on OneSignal: the browser's
 * opt-out and the revoke of this browser's subscription run together, and the whole release resolves
 * at the bound whatever either call does. A hung, throwing or rejecting call costs at most the bound,
 * and the sign-out goes on. The revoke is best-effort: the API stops sending to a row it cannot reach.
 */

export const RELEASE_TIMEOUT_MS = 3_000;

export interface PushRelease {
  subscriptionId: string | null;
  optOut: () => Promise<unknown>;
  revoke: (subscriptionId: string) => Promise<unknown>;
}

async function attempt(run: () => Promise<unknown>): Promise<void> {
  try {
    await run();
  } catch {
    // Best effort: a failure here never stops the sign-out.
  }
}

export function releaseWithin(
  release: PushRelease,
  timeoutMs: number = RELEASE_TIMEOUT_MS,
): Promise<void> {
  const id = release.subscriptionId;
  const calls: Promise<void>[] = [attempt(release.optOut)];
  if (id !== null) calls.push(attempt(() => release.revoke(id)));

  let timer: ReturnType<typeof setTimeout> | undefined;
  const bound = new Promise<void>((resolve) => {
    timer = setTimeout(resolve, timeoutMs);
  });
  const settled = Promise.allSettled(calls).then(() => undefined);
  return Promise.race([settled, bound]).finally(() => clearTimeout(timer));
}
