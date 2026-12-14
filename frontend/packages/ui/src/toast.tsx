"use client";

import { Toast as BaseToast, type ToastObject } from "@base-ui/react/toast";
import { X } from "lucide-react";
import type { ReactNode } from "react";

import { cn } from "./cn";

export const toastManager = BaseToast.createToastManager();

type ToastKind = "success" | "error" | "info";

const DOT: Record<ToastKind, string> = {
  success: "bg-sandy",
  error: "bg-danger ring-2 ring-paper",
  info: "",
};

function ToastItem({ toast }: { toast: ToastObject<object> }) {
  const kind = (toast.type ?? "info") as ToastKind;
  return (
    <BaseToast.Root
      toast={toast}
      data-tone="ink"
      className="flex items-start gap-3 rounded-card-sm bg-ink p-4 text-paper transition-[opacity,transform] duration-base ease-out-quart data-ending-style:opacity-0 data-starting-style:translate-y-2 data-starting-style:opacity-0 motion-reduce:transition-none"
    >
      {DOT[kind] ? (
        <span aria-hidden="true" className={cn("mt-1.5 size-2 shrink-0 rounded-full", DOT[kind])} />
      ) : null}
      <BaseToast.Content className="min-w-0 flex-1">
        <BaseToast.Title className="m-0 font-sans text-body font-medium text-paper" />
        <BaseToast.Description className="m-0 mt-1 font-sans text-body-sm text-mortar" />
      </BaseToast.Content>
      <BaseToast.Close
        aria-label="Dismiss notification"
        className="inline-flex size-11 -m-2.5 shrink-0 cursor-pointer items-center justify-center rounded-btn-sm text-paper hover:bg-umber"
      >
        <X aria-hidden="true" size={18} strokeWidth={1.5} />
      </BaseToast.Close>
    </BaseToast.Root>
  );
}

function ToastList() {
  const { toasts } = BaseToast.useToastManager();
  return (
    <BaseToast.Portal>
      <BaseToast.Viewport className="fixed right-4 bottom-4 z-50 flex w-[min(24rem,calc(100vw-2rem))] flex-col gap-2 outline-none">
        {toasts.map((toast) => (
          <ToastItem key={toast.id} toast={toast} />
        ))}
      </BaseToast.Viewport>
    </BaseToast.Portal>
  );
}

export function ToastProvider({ children }: { children: ReactNode }) {
  return (
    <BaseToast.Provider toastManager={toastManager} timeout={5000} limit={3}>
      {children}
      <ToastList />
    </BaseToast.Provider>
  );
}

export function useToast() {
  return {
    success(title: string, description?: string) {
      return toastManager.add({ title, description, type: "success" });
    },
    error(title: string, description?: string) {
      return toastManager.add({ title, description, type: "error", priority: "high" });
    },
    info(title: string, description?: string) {
      return toastManager.add({ title, description, type: "info" });
    },
    close(id?: string) {
      toastManager.close(id);
    },
  };
}
