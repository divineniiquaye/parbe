"use client";

import { useCallback, useTransition } from "react";

import { ROLE_LABEL } from "@/lib/roles";
import {
  buttonClass,
  cn,
  Menu,
  MenuContent,
  MenuItem,
  MenuTrigger,
  toastManager,
} from "@superhost/ui";
import { type MemberRole, memberRoleValues } from "@superhost/validation";

import { changeMemberRoleAction } from "../actions";

export function RoleMenu({
  memberId,
  name,
  role,
  canGrantElevated,
}: {
  memberId: string;
  name: string;
  role: MemberRole;
  canGrantElevated: boolean;
}) {
  const [pending, startTransition] = useTransition();

  const choose = useCallback(
    (next: MemberRole) => {
      if (next === role) return;
      startTransition(async () => {
        const result = await changeMemberRoleAction(memberId, next);
        if (result.ok) {
          toastManager.add({ title: `${name} is now ${ROLE_LABEL[next]}`, type: "success" });
        } else {
          toastManager.add({
            title: "Could not change the role",
            description: result.error,
            type: "error",
            priority: "high",
          });
        }
      });
    },
    [memberId, name, role],
  );

  return (
    <Menu>
      <MenuTrigger
        disabled={pending}
        aria-label={`Change role for ${name}, currently ${ROLE_LABEL[role]}`}
        className={cn(buttonClass({ variant: "ghost", size: "sm" }), "min-h-11 whitespace-nowrap")}
      >
        Change role
      </MenuTrigger>
      <MenuContent align="end">
        {memberRoleValues
          .filter((option) => canGrantElevated || (option !== "owner" && option !== "admin"))
          .map((option) => (
            <RoleMenuItem
              key={option}
              option={option}
              isCurrent={option === role}
              onChoose={choose}
            />
          ))}
      </MenuContent>
    </Menu>
  );
}

function RoleMenuItem({
  option,
  isCurrent,
  onChoose,
}: {
  option: MemberRole;
  isCurrent: boolean;
  onChoose: (next: MemberRole) => void;
}) {
  const choose = useCallback(() => onChoose(option), [onChoose, option]);
  return (
    <MenuItem onClick={choose}>
      {ROLE_LABEL[option]}
      {isCurrent ? " (current)" : ""}
    </MenuItem>
  );
}
