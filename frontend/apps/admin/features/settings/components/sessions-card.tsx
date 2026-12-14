"use client";

import { useRouter } from "next/navigation";
import { type ReactNode, useCallback, useState, useTransition } from "react";

import type { OwnSession, SessionsResult } from "@superhost/auth";
import {
  Button,
  buttonClass,
  Card,
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogTitle,
  DialogTrigger,
  MonoLabel,
  SectionHeading,
  Tag,
} from "@superhost/ui";

import { signOutEverywhereAction, signOutSessionAction } from "../sessions-actions";

/*
 * Your sessions (SEC-01). The same list as the web account, read on the server for the signed-in
 * person only. Times read in Ghana time so server and browser render the same.
 */

const SIGNED_OUT_EVERYWHERE = "/sign-in?notice=signed-out-everywhere";

const WHEN = new Intl.DateTimeFormat("en-GB", {
  day: "numeric",
  month: "short",
  year: "numeric",
  hour: "2-digit",
  minute: "2-digit",
  timeZone: "Africa/Accra",
});

function when(iso: string | null): string {
  return iso ? WHEN.format(new Date(iso)) : "—";
}

export function SessionsCard({ result }: { result: SessionsResult<{ sessions: OwnSession[] }> }) {
  const loadError = result.ok ? null : result.message;
  const sessions = result.ok ? result.data.sessions : [];
  const onlyThisDevice = !loadError && sessions.every((session) => session.current);

  return (
    <Card size="sm" className="@container flex min-w-0 flex-col gap-6">
      <SectionHeading as="h2" className="text-subheading-lg md:text-subheading-lg">
        Your sessions
      </SectionHeading>
      <p className="m-0 max-w-[60ch] font-sans text-body-sm text-slate">
        Each browser signed in to your account, newest first. The IP address is the one we stored
        when that browser signed in. Only you can see this list.
      </p>

      {loadError ? (
        <p role="alert" className="m-0 font-sans text-body-sm text-danger">
          {loadError}
        </p>
      ) : (
        <ul aria-label="Your sessions" className="m-0 flex list-none flex-col gap-4 p-0">
          {sessions.map((session) => (
            <SessionItem key={session.id} session={session} />
          ))}
        </ul>
      )}

      {onlyThisDevice ? (
        <p className="m-0 font-sans text-body-sm text-slate">No other device is signed in.</p>
      ) : null}

      {loadError ? null : (
        <div className="border-t border-mortar pt-5">
          <SignOutEverywhere />
        </div>
      )}
    </Card>
  );
}

function SessionItem({ session }: { session: OwnSession }) {
  return (
    <li className="flex flex-col gap-3 border-t border-mortar pt-4 first:border-t-0 first:pt-0">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap items-center gap-2">
          <span className="font-sans text-body font-medium text-ink">{session.device}</span>
          {session.current ? <Tag>This device</Tag> : null}
        </div>
        {session.current ? null : <SignOutOne session={session} />}
      </div>
      <dl className="m-0 grid grid-cols-1 gap-x-6 gap-y-3 sm:grid-cols-3">
        <Detail label="IP address">{session.ipAddress ?? "—"}</Detail>
        <Detail label="Signed in">{when(session.signedInAt)}</Detail>
        <Detail label="Last active">{when(session.lastActiveAt)}</Detail>
      </dl>
    </li>
  );
}

function Detail({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-0.5">
      <dt>
        <MonoLabel>{label}</MonoLabel>
      </dt>
      <dd className="m-0 break-words font-sans text-body-sm text-ink">{children}</dd>
    </div>
  );
}

function SignOutOne({ session }: { session: OwnSession }) {
  const router = useRouter();
  const [open, setOpen] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [pending, startTransition] = useTransition();

  const signOut = useCallback(() => {
    setError(null);
    startTransition(async () => {
      const result = await signOutSessionAction(session.id);
      if (result.ok) {
        setOpen(false);
        router.refresh();
      } else {
        setError(result.message);
      }
    });
  }, [router, session.id]);

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger
        className={buttonClass({ variant: "ghost", size: "sm" })}
        aria-label={`Sign out ${session.device}`}
      >
        Sign out
      </DialogTrigger>
      <DialogContent>
        <DialogTitle>Sign out {session.device}?</DialogTitle>
        <DialogDescription>
          That browser is signed out at once and must sign in again. Nothing else on your account
          changes.
        </DialogDescription>
        <div aria-live="polite" className="mt-4 min-h-5 font-sans text-body-sm text-danger">
          {error}
        </div>
        <div className="mt-4 flex flex-wrap justify-end gap-3">
          <DialogClose className={buttonClass({ variant: "ghost", size: "sm" })}>
            Keep signed in
          </DialogClose>
          <Button variant="danger" size="sm" loading={pending} onClick={signOut}>
            Sign out
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}

function SignOutEverywhere() {
  const [open, setOpen] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [pending, startTransition] = useTransition();

  const signOut = useCallback(() => {
    setError(null);
    startTransition(async () => {
      const result = await signOutEverywhereAction();
      if (result.ok) {
        // The cookies are already cleared; a full load shows the sign-in page with nothing cached.
        window.location.assign(SIGNED_OUT_EVERYWHERE);
        return;
      }
      setError(result.message);
    });
  }, []);

  return (
    <div className="flex flex-col gap-3">
      <p className="m-0 font-sans text-body-sm text-slate">
        Signing out of all sessions ends every browser on your account, this one too.
      </p>
      <Dialog open={open} onOpenChange={setOpen}>
        <DialogTrigger className={buttonClass({ variant: "danger", size: "sm" })}>
          Sign out of all sessions
        </DialogTrigger>
        <DialogContent>
          <DialogTitle>Sign out of all sessions?</DialogTitle>
          <DialogDescription>
            Every browser on your account is signed out, this one too. You will need to sign in
            again here and on every other device.
          </DialogDescription>
          <div aria-live="polite" className="mt-4 min-h-5 font-sans text-body-sm text-danger">
            {error}
          </div>
          <div className="mt-4 flex flex-wrap justify-end gap-3">
            <DialogClose className={buttonClass({ variant: "ghost", size: "sm" })}>
              Keep signed in
            </DialogClose>
            <Button variant="danger" size="sm" loading={pending} onClick={signOut}>
              Sign out everywhere
            </Button>
          </div>
        </DialogContent>
      </Dialog>
    </div>
  );
}
