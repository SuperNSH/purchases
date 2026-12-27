export type ProductKind = "consumable" | "nonConsumable" | "subscription" | "oneTime";

export interface Product {
  id: string;
  title: string;
  description: string;
  price: string;
  currencyCode?: string;
  kind: ProductKind;
}

export type PurchaseState = "pending" | "purchased" | "restored";

export interface Purchase {
  id: string;
  productId: string;
  state: PurchaseState;
  receipt: string;
  purchasedAtMs?: number;
}

export interface Entitlement {
  productId: string;
  active: boolean;
  expiresAtMs?: number;
}
