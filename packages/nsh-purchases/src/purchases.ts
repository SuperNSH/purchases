import type { PurchasesBackend } from "./backend";
import { asPurchasesError, purchasesError, type PurchasesError } from "./errors";
import { rustBackend } from "./rust";
import type { PurchaseOptions } from "./options";
import type { Entitlement, Product, Purchase } from "./store";

type Outcome = { ok: true; value: Purchase } | { ok: false; error: PurchasesError };

export class Purchases {
  private readonly backend: PurchasesBackend;
  private initialized = false;
  private busy = false;
  private waiting: ((outcome: Outcome) => void) | null = null;

  constructor(options: { backend?: PurchasesBackend } = {}) {
    this.backend = options.backend ?? rustBackend();
  }

  isAvailable(): Promise<boolean> {
    return this.settle(() => this.backend.isAvailable());
  }

  async initialize(): Promise<void> {
    if (this.initialized) return;
    await this.settle(() => this.backend.initialize());
    this.initialized = true;
  }

  products(ids: string[]): Promise<Product[]> {
    if (ids.length === 0) {
      return Promise.reject(purchasesError("ERR_PURCHASES_INVALID_ARGUMENT"));
    }
    return this.initializedCall(() => this.backend.products(ids));
  }

  purchase(productId: string, options: PurchaseOptions = {}): Promise<Purchase> {
    const invalid =
      productId.trim() === "" ||
      (options.quantity !== undefined && !(options.quantity > 0)) ||
      (options.timeoutMs !== undefined && !(options.timeoutMs > 0));
    if (invalid) {
      return Promise.reject(purchasesError("ERR_PURCHASES_INVALID_ARGUMENT"));
    }
    if (!this.initialized) {
      return Promise.reject(purchasesError("ERR_PURCHASES_NOT_INITIALIZED"));
    }
    if (this.busy) {
      return Promise.reject(purchasesError("ERR_PURCHASES_IN_PROGRESS"));
    }
    this.busy = true;
    return new Promise<Purchase>((resolve, reject) => {
      let settled = false;
      let timer: ReturnType<typeof setTimeout> | null = null;
      const settle = (outcome: Outcome) => {
        if (settled) return;
        settled = true;
        if (timer !== null) clearTimeout(timer);
        if (this.waiting === settle) this.waiting = null;
        if (outcome.ok) resolve(outcome.value);
        else reject(outcome.error);
      };
      this.waiting = settle;
      if (options.timeoutMs !== undefined) {
        timer = setTimeout(() => {
          if (this.waiting === settle) {
            this.busy = false;
            this.waiting = null;
          }
          settle({ ok: false, error: purchasesError("ERR_PURCHASES_TIMEOUT") });
        }, options.timeoutMs);
      }
      let call: Promise<Purchase>;
      try {
        call = this.backend.purchase(productId, options);
      } catch (error: unknown) {
        call = Promise.reject(error);
      }
      const answerFreesGate = () => this.waiting === settle || this.waiting === null;
      call.then(
        (value) => {
          if (answerFreesGate()) this.busy = false;
          settle({ ok: true, value });
        },
        (error: unknown) => {
          if (answerFreesGate()) this.busy = false;
          settle({ ok: false, error: asPurchasesError(error) });
        },
      );
    });
  }

  finish(purchase: Purchase): Promise<void> {
    return this.initializedCall(() => this.backend.finish(purchase));
  }

  consume(purchase: Purchase): Promise<void> {
    return this.initializedCall(() => this.backend.consume(purchase));
  }

  restore(): Promise<Purchase[]> {
    return this.initializedCall(() => this.backend.restore());
  }

  pending(): Promise<Purchase[]> {
    return this.initializedCall(() => this.backend.pending());
  }

  entitlements(): Promise<Entitlement[]> {
    return this.initializedCall(() => this.backend.entitlements());
  }

  countryCode(): Promise<string> {
    return this.initializedCall(() => this.backend.countryCode());
  }

  cancel(): boolean {
    const busy = this.busy;
    const waiting = this.waiting;
    this.waiting = null;
    this.busy = false;
    waiting?.({ ok: false, error: purchasesError("ERR_PURCHASES_CANCELLED") });
    if (busy) {
      try {
        this.backend.cancel();
      } catch {
      }
    }
    return busy;
  }

  private initializedCall<T>(operation: () => Promise<T>): Promise<T> {
    if (!this.initialized) {
      return Promise.reject(purchasesError("ERR_PURCHASES_NOT_INITIALIZED"));
    }
    return this.settle(operation);
  }

  private async settle<T>(operation: () => Promise<T>): Promise<T> {
    try {
      return await operation();
    } catch (error) {
      throw asPurchasesError(error);
    }
  }
}
