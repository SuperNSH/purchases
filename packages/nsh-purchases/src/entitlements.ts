import { cleanup, effect, lifecycle, signal } from "nsh";
import { asPurchasesError, type PurchasesError } from "./errors";
import { Purchases } from "./purchases";
import type { Entitlement } from "./store";

export type EntitlementsState =
  | { status: "checking" }
  | { status: "ready"; entitlements: Entitlement[] }
  | { status: "failed"; error: PurchasesError };

export interface Entitlements {
  state(): EntitlementsState;
  refresh(): void;
}

export interface UseEntitlementsOptions {
  purchases?: Purchases;
}

function lifecycleState(): "active" | "inactive" | "background" {
  return typeof lifecycle === "function" ? lifecycle() : "active";
}

export function useEntitlements(options: UseEntitlementsOptions = {}): Entitlements {
  const purchases = options.purchases ?? new Purchases();
  const state = signal<EntitlementsState>({ status: "checking" });
  let shown = "checking";
  let latest = 0;
  let gone = false;

  const show = (next: EntitlementsState) => {
    const key = describeKey(next);
    if (key === shown) return;
    shown = key;
    state.set(next);
  };

  const check = () => {
    if (gone) return;
    const attempt = ++latest;
    purchases.entitlements().then(
      (entitlements) => {
        if (attempt === latest) show({ status: "ready", entitlements });
      },
      (error: unknown) => {
        if (attempt === latest) show({ status: "failed", error: asPurchasesError(error) });
      },
    );
  };

  effect(() => {
    if (lifecycleState() === "active") check();
  });
  cleanup(() => {
    gone = true;
    latest += 1;
  });
  return { state: () => state(), refresh: check };
}

function describeKey(state: EntitlementsState): string {
  if (state.status === "ready") return `ready ${JSON.stringify(state.entitlements)}`;
  if (state.status === "failed") return `failed ${state.error.code}`;
  return "checking";
}
