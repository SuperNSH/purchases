import type { PurchaseOptions } from "./options";
import type { Entitlement, Product, Purchase } from "./store";

export interface PurchasesBackend {
  isAvailable(): Promise<boolean>;
  initialize(): Promise<void>;
  products(ids: string[]): Promise<Product[]>;
  purchase(productId: string, options: PurchaseOptions): Promise<Purchase>;
  finish(purchase: Purchase): Promise<void>;
  consume(purchase: Purchase): Promise<void>;
  restore(): Promise<Purchase[]>;
  pending(): Promise<Purchase[]>;
  entitlements(): Promise<Entitlement[]>;
  countryCode(): Promise<string>;
  cancel(): void;
}
