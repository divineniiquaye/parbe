"use client";

import { type FormEvent, startTransition, useActionState, useCallback, useState } from "react";

import type { ActionResult } from "@/lib/action-result";
import { ROLE_LABEL } from "@/lib/roles";
import {
  Button,
  Field,
  FieldLabel,
  Input,
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@parbe/ui";
import { type Invitation, type MemberRole, memberRoleValues } from "@parbe/validation";

import { inviteMemberAction } from "../actions";

export function InviteForm({ canInviteElevated }: { canInviteElevated: boolean }) {
  const [state, formAction, pending] = useActionState<ActionResult<Invitation> | null, FormData>(
    inviteMemberAction,
    null,
  );
  const [localError, setLocalError] = useState<string | null>(null);

  const roles: MemberRole[] = memberRoleValues.filter(
    (role) => canInviteElevated || role === "member",
  );

  const clearLocalError = useCallback(() => setLocalError(null), []);

  const submit = useCallback(
    (event: FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      setLocalError(null);
      const form = new FormData(event.currentTarget);
      const role = String(form.get("role") ?? "");
      const payload = new FormData();
      payload.set(
        "payload",
        JSON.stringify({ email: String(form.get("email") ?? "").trim(), role }),
      );
      startTransition(() => formAction(payload));
    },
    [formAction],
  );

  const fieldError = localError ?? (state && !state.ok ? state.fields?.email : undefined);
  const generalError = state && !state.ok && !state.fields ? state.error : null;
  const result = state && state.ok ? state.data : null;

  return (
    <div className="flex flex-col gap-5">
      <form noValidate onSubmit={submit} className="flex flex-col gap-5">
        <Field invalid={Boolean(fieldError)}>
          <FieldLabel htmlFor="invite-email">Email</FieldLabel>
          <Input
            id="invite-email"
            name="email"
            type="email"
            autoComplete="off"
            inputMode="email"
            maxLength={254}
            placeholder="name@example.com"
            aria-invalid={fieldError ? true : undefined}
            onChange={clearLocalError}
          />
          {fieldError ? (
            <p className="m-0 font-sans text-body-sm text-danger">{fieldError}</p>
          ) : null}
        </Field>

        <Field>
          <FieldLabel>Role</FieldLabel>
          <Select name="role" items={roleChoices(roles)} defaultValue="member">
            <SelectTrigger>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {roles.map((role) => (
                <SelectItem key={role} value={role}>
                  {ROLE_LABEL[role]}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </Field>
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div aria-live="polite" className="min-h-5 font-sans text-body-sm text-danger">
            {generalError}
          </div>
          <Button type="submit" loading={pending}>
            Invite
          </Button>
        </div>
      </form>

      {result ? (
        <p
          role="status"
          className="m-0 rounded-btn-sm bg-sandy p-4 font-sans text-body-sm text-ink"
        >
          {result.email} is invited as {ROLE_LABEL[result.role]}. They join when they sign in with
          this email address.
        </p>
      ) : null}
    </div>
  );
}

function roleChoices(roles: MemberRole[]) {
  return roles.map((role) => ({ value: role, label: ROLE_LABEL[role] }));
}
