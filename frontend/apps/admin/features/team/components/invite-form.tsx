"use client";

import { type FormEvent, startTransition, useActionState, useCallback, useState } from "react";

import { GHANA_PHONE_MESSAGE, GHANA_PREFIXES, invitePhoneNumber } from "@/features/auth";
import type { ActionResult } from "@/lib/action-result";
import { ROLE_LABEL } from "@/lib/roles";
import {
  Button,
  Field,
  FieldLabel,
  Input,
  PhoneInput,
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
  Tabs,
  TabsList,
  TabsPanel,
  TabsTab,
} from "@superhost/ui";
import {
  formatPhone,
  type InviteOutcome,
  type MemberRole,
  memberRoleValues,
} from "@superhost/validation";

import { inviteMemberAction } from "../actions";
import { type DeliveryChannel, invitedNote } from "../invitation-email";

export function InviteForm({ canInviteElevated }: { canInviteElevated: boolean }) {
  const [state, formAction, pending] = useActionState<ActionResult<InviteOutcome> | null, FormData>(
    inviteMemberAction,
    null,
  );
  const [channel, setChannel] = useState<DeliveryChannel>("email");
  const [localError, setLocalError] = useState<string | null>(null);

  const roles: MemberRole[] = memberRoleValues.filter(
    (role) => canInviteElevated || (role !== "owner" && role !== "admin"),
  );

  const selectChannel = useCallback((value: string) => {
    setChannel(value === "sms" ? "sms" : "email");
    setLocalError(null);
  }, []);

  const clearLocalError = useCallback(() => setLocalError(null), []);

  const submit = useCallback(
    (event: FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      setLocalError(null);
      const form = new FormData(event.currentTarget);
      const role = String(form.get("role") ?? "");
      const payload = new FormData();
      if (channel === "sms") {
        // Checked before the action runs: a number outside +233 never reaches the server.
        const phone = invitePhoneNumber(form.get("phone"));
        if (!phone) {
          setLocalError(GHANA_PHONE_MESSAGE);
          return;
        }
        payload.set("payload", JSON.stringify({ phone, role }));
      } else {
        payload.set(
          "payload",
          JSON.stringify({ email: String(form.get("email") ?? "").trim(), role }),
        );
      }
      startTransition(() => formAction(payload));
    },
    [channel, formAction],
  );

  const fieldError =
    localError ?? (state && !state.ok ? (state.fields?.email ?? state.fields?.phone) : undefined);
  const generalError = state && !state.ok && !state.fields ? state.error : null;
  const result = state && state.ok ? state.data : null;

  return (
    <div className="flex flex-col gap-5">
      <form noValidate onSubmit={submit} className="flex flex-col gap-5">
        <Tabs value={channel} onValueChange={selectChannel}>
          <TabsList aria-label="Where to send the invitation" className="w-full">
            <TabsTab value="email" className="flex-1 justify-center">
              Email
            </TabsTab>
            <TabsTab value="sms" className="flex-1 justify-center">
              Phone
            </TabsTab>
          </TabsList>
          <TabsPanel value="email" className="pt-4">
            <Field>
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
              />
              {fieldError && channel === "email" ? (
                <p className="m-0 font-sans text-body-sm text-danger">{fieldError}</p>
              ) : null}
            </Field>
          </TabsPanel>
          <TabsPanel value="sms" className="pt-4">
            <div className="flex flex-col gap-2">
              <PhoneInput
                id="invite-phone"
                name="phone"
                label="Phone"
                required
                allowedPrefixes={GHANA_PREFIXES}
                countryRuleMessage={GHANA_PHONE_MESSAGE}
                error={channel === "sms" ? fieldError : null}
                describedBy="invite-phone-note"
                onChange={clearLocalError}
              />
              <p id="invite-phone-note" className="m-0 font-sans text-body-sm text-slate">
                A Ghana mobile number. The SMS invitation is sent to this number.
              </p>
            </div>
          </TabsPanel>
        </Tabs>

        <Field>
          <FieldLabel>Role</FieldLabel>
          <Select name="role" items={roleChoices(roles)} defaultValue="cleaner">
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
          {result.result === "member_added"
            ? `${result.member.name} was already signed up, so they joined as ${ROLE_LABEL[result.member.role]} at once.`
            : invitedNote(
                result.emailStatus ?? result.smsStatus,
                result.invitation.email ??
                  (result.invitation.phone ? formatPhone(result.invitation.phone) : ""),
                ROLE_LABEL[result.invitation.role],
                result.invitation.email ? "email" : "sms",
              )}
        </p>
      ) : null}
    </div>
  );
}

function roleChoices(roles: MemberRole[]) {
  return roles.map((role) => ({ value: role, label: ROLE_LABEL[role] }));
}
