"use client";

import { useCallback, useState } from "react";

import { Button } from "@superhost/ui";

import { authClient } from "../../../lib/auth-client";
import { endChatSession } from "../../chat";
import { releaseBrowserPushForSignOut } from "../../notifications";

/*
 * Signing out calls the auth host through the same-origin proxy. The session cookie is scoped to
 * the whole domain, so this ends the session on the staff portal too; the chat cookie is dropped
 * and a full page load then makes sure nothing cached from the signed-in state stays on screen.
 */
export function SignOutButton() {
  const [pending, setPending] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);

  const signOut = useCallback(async () => {
    setPending(true);
    setFailure(null);
    await releaseBrowserPushForSignOut();
    const { error } = await authClient.signOut();
    if (error) {
      setPending(false);
      setFailure("We could not sign you out. Try again in a moment.");
      return;
    }
    await endChatSession().catch(() => undefined);
    window.location.assign("/");
  }, []);

  return (
    <div className="flex flex-col gap-3">
      <div>
        <Button type="button" variant="ghost" loading={pending} onClick={signOut}>
          Sign out
        </Button>
      </div>
      <p aria-live="polite" className="m-0 min-h-5 font-sans text-body-sm text-danger">
        {failure ?? ""}
      </p>
    </div>
  );
}
