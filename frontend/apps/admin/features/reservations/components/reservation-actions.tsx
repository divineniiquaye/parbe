"use client";

import { useRouter } from "next/navigation";
import { useCallback, useState, useTransition } from "react";

import { canManage, canSeeCleaning, type StaffRole } from "@/lib/roles";
import {
  Button,
  buttonClass,
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogTitle,
  DialogTrigger,
  toastManager,
} from "@superhost/ui";
import type { Reservation } from "@superhost/validation";

import { cancelReservationAction, checkInAction, checkOutAction } from "../actions";
import { RequestActions } from "./request-actions";

export function ReservationActions({
  reservation,
  role,
}: {
  reservation: Reservation;
  role: StaffRole;
}) {
  const router = useRouter();
  const [pending, startTransition] = useTransition();
  const [cancelOpen, setCancelOpen] = useState(false);
  const [move, setMove] = useState<"in" | "out" | null>(null);
  const status = reservation.status;
  const isRequest = reservation.source === "website" && status === "tentative";
  const paymentBlocked = reservation.source === "website" && reservation.paymentStatus !== "paid";
  const canCheckIn = (status === "tentative" || status === "confirmed") && !paymentBlocked;
  const canCheckOut = status === "confirmed" || status === "checked_in";
  const canCancel = (status === "tentative" || status === "confirmed") && canManage(role);
  const seesCleaning = canSeeCleaning(role);

  const checkIn = useCallback(() => {
    startTransition(async () => {
      const result = await checkInAction(reservation.id);
      if (result.ok) {
        setMove(null);
        toastManager.add({
          title: "Checked in",
          description: reservation.guestName,
          type: "success",
        });
        router.refresh();
      } else {
        toastManager.add({
          title: "Check-in failed",
          description: result.error,
          type: "error",
          priority: "high",
        });
      }
    });
  }, [reservation.guestName, reservation.id, router]);

  const checkOut = useCallback(() => {
    startTransition(async () => {
      const result = await checkOutAction(reservation.id);
      if (result.ok) {
        setMove(null);
        toastManager.add({
          title: "Checked out",
          description: "Turnover cleaning created.",
          type: "success",
        });
        if (seesCleaning) {
          router.push(`/cleaning/${result.data.cleaningTask.id}`);
        } else {
          router.refresh();
        }
      } else {
        toastManager.add({
          title: "Check-out failed",
          description: result.error,
          type: "error",
          priority: "high",
        });
      }
    });
  }, [reservation.id, router, seesCleaning]);

  const startCheckIn = useCallback(() => setMove("in"), []);
  const startCheckOut = useCallback(() => setMove("out"), []);
  const onMoveOpenChange = useCallback((open: boolean) => {
    if (!open) setMove(null);
  }, []);

  const cancel = useCallback(() => {
    startTransition(async () => {
      const result = await cancelReservationAction(reservation.id);
      if (result.ok) {
        setCancelOpen(false);
        toastManager.add({
          title: "Stay cancelled",
          description: "The nights are free again.",
          type: "success",
        });
        router.refresh();
      } else {
        toastManager.add({
          title: "Could not cancel",
          description: result.error,
          type: "error",
          priority: "high",
        });
      }
    });
  }, [reservation.id, router]);

  if (isRequest) return <RequestActions reservation={reservation} />;
  if (!canCheckIn && !canCheckOut && !canCancel) return null;

  return (
    <div className="flex flex-wrap items-center gap-3">
      {canCheckIn ? (
        <Button variant="ghost" size="sm" loading={pending} onClick={startCheckIn}>
          Check in
        </Button>
      ) : paymentBlocked ? (
        <p className="m-0 font-sans text-body-sm text-slate">
          Check-in opens when the guest has paid.
        </p>
      ) : null}
      {canCheckOut ? (
        <Button size="sm" loading={pending} onClick={startCheckOut}>
          Check out
        </Button>
      ) : null}
      <Dialog open={move !== null} onOpenChange={onMoveOpenChange}>
        <DialogContent>
          <DialogTitle>
            {move === "out"
              ? `Check out ${reservation.guestName}?`
              : `Check in ${reservation.guestName}?`}
          </DialogTitle>
          <DialogDescription>
            {move === "out"
              ? "This closes the stay and creates the turnover cleaning. A checked-out stay cannot be reopened."
              : "This marks the guest as staying. Check the dates before confirming."}
          </DialogDescription>
          <div className="mt-6 flex flex-wrap justify-end gap-3">
            <DialogClose className={buttonClass({ variant: "ghost", size: "sm" })}>
              Keep as is
            </DialogClose>
            <Button
              variant={move === "out" ? "danger" : "primary"}
              size="sm"
              loading={pending}
              onClick={move === "out" ? checkOut : checkIn}
            >
              {move === "out" ? "Check out" : "Check in"}
            </Button>
          </div>
        </DialogContent>
      </Dialog>
      {canCancel ? (
        <Dialog open={cancelOpen} onOpenChange={setCancelOpen}>
          <DialogTrigger className={buttonClass({ variant: "danger", size: "sm" })}>
            Cancel stay
          </DialogTrigger>
          <DialogContent>
            <DialogTitle>Cancel {reservation.guestName}&apos;s stay?</DialogTitle>
            <DialogDescription>
              The nights are freed for other bookings. The stay stays in the history as cancelled.
            </DialogDescription>
            <div className="mt-6 flex flex-wrap justify-end gap-3">
              <DialogClose className={buttonClass({ variant: "ghost", size: "sm" })}>
                Keep stay
              </DialogClose>
              <Button variant="danger" size="sm" loading={pending} onClick={cancel}>
                Cancel stay
              </Button>
            </div>
          </DialogContent>
        </Dialog>
      ) : null}
    </div>
  );
}
