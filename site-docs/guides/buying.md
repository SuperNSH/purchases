---
title: Buy, Finish & Restore
summary: The purchase flow, pending purchases, entitlements and error codes.
---

## The flow

1. Call `initialize()`. Every call except `isAvailable()` and `cancel()` needs it to have succeeded.
2. Load products by id.
3. Call `purchase`. It resolves once, with a purchase or a coded error.
4. Deliver what the user bought, then call `finish`, or `consume` for a consumable.

```tsx
import { PurchasesError, type Purchases } from "nsh-purchases";

export async function buy(purchases: Purchases, productId: string): Promise<string> {
  try {
    await purchases.initialize();
    const purchase = await purchases.purchase(productId, { timeoutMs: 120_000 });
    if (purchase.state === "pending") return "waiting for approval";
    await purchases.finish(purchase);
    return "done";
  } catch (error) {
    return error instanceof PurchasesError ? error.code : "unknown error";
  }
}
```

```rust
use std::time::Duration;

use nsh_purchases::{PurchaseOptions, PurchaseState, Purchases};

pub async fn buy(purchases: &Purchases, product_id: &str) -> &'static str {
    if let Err(error) = purchases.initialize().await {
        return error.code();
    }
    let mut options = PurchaseOptions::default();
    options.timeout = Some(Duration::from_secs(120));
    let purchase = match purchases.purchase(product_id, options).await {
        Ok(purchase) => purchase,
        Err(error) => return error.code(),
    };
    if purchase.state == PurchaseState::Pending {
        return "waiting for approval";
    }
    match purchases.finish(&purchase).await {
        Ok(()) => "done",
        Err(error) => error.code(),
    }
}
```

A pending purchase is not an error. It resolves successfully with the state `pending`.

## Finish or consume

Use `consume` for a consumable, so it can be bought again. Use `finish` for everything else. `consume` on a non-consumable or subscription fails with `ERR_PURCHASES_INVALID_ARGUMENT`.

On Android this check covers only unfinished purchases. If you already finished a non-consumable or subscription, `consume` passes it to your host, so check the product kind before you call it.

## Unfinished and past purchases

`pending()` returns purchases that were never finished. `restore()` asks the store for past purchases. Run `pending()` after startup so a purchase cut off by a crash still gets delivered.

```tsx
import type { Purchase, Purchases } from "nsh-purchases";

export async function recover(purchases: Purchases, deliver: (purchase: Purchase) => void): Promise<void> {
  await purchases.initialize();
  for (const purchase of await purchases.pending()) {
    if (purchase.state === "pending") continue;
    deliver(purchase);
    await purchases.finish(purchase);
  }
}
```

```rust
use nsh_purchases::{Purchase, PurchaseState, Purchases, PurchasesError};

pub async fn recover(
    purchases: &Purchases,
    deliver: impl Fn(&Purchase),
) -> Result<(), PurchasesError> {
    purchases.initialize().await?;
    for purchase in purchases.pending().await? {
        if purchase.state == PurchaseState::Pending {
            continue;
        }
        deliver(&purchase);
        purchases.finish(&purchase).await?;
    }
    Ok(())
}
```

This sample finishes every purchase. Call `consume` instead for your consumable product ids.

## Entitlements

`entitlements()` asks the store what the user owns now. Each entry has a product id, an `active` flag and an optional expiry time in milliseconds.

`useEntitlements` and `use_entitlements` keep that answer in a signal and read it again when the app becomes active. Pass the instance you initialize. If the first read runs before `initialize()` succeeds, the state is failed with `ERR_PURCHASES_NOT_INITIALIZED`, so call `refresh()` afterwards.

```tsx
import { Text } from "nsh";
import { Purchases, useEntitlements } from "nsh-purchases";

const purchases = new Purchases();

export function ProBadge() {
  const owned = useEntitlements({ purchases });
  void purchases.initialize().then(
    () => owned.refresh(),
    () => owned.refresh(),
  );

  const label = (): string => {
    const state = owned.state();
    if (state.status !== "ready") return state.status;
    return state.entitlements.some((item) => item.productId === "pro_unlock" && item.active) ? "Pro" : "Free";
  };

  return <Text>{label()}</Text>;
}
```

```rust
use nsh_purchases::{Entitlements, EntitlementsState, Purchases, use_entitlements};

pub fn owned(purchases: &Purchases) -> Entitlements {
    use_entitlements(purchases)
}

pub fn has_pro(entitlements: &Entitlements) -> bool {
    match entitlements.state() {
        EntitlementsState::Ready(items) => items
            .iter()
            .any(|item| item.product_id == "pro_unlock" && item.active),
        EntitlementsState::Checking | EntitlementsState::Failed(_) => false,
    }
}
```

## Cancel and timeout

`cancel()` ends the running purchase with `ERR_PURCHASES_CANCELLED` and returns `true`. It returns `false` when nothing was running. A timeout ends the call with `ERR_PURCHASES_TIMEOUT`. Both free the way for the next purchase. A store answer that arrives late is dropped, so check `pending()`.

## Error codes

| Code | Meaning |
| --- | --- |
| `ERR_PURCHASES_NOT_AVAILABLE` | No store on this target, or no host registered |
| `ERR_PURCHASES_NOT_INITIALIZED` | `initialize()` has not succeeded |
| `ERR_PURCHASES_IN_PROGRESS` | A purchase is already running |
| `ERR_PURCHASES_TIMEOUT` | Your timeout passed |
| `ERR_PURCHASES_CANCELLED` | The user or the app cancelled |
| `ERR_PURCHASES_PRODUCT_NOT_FOUND` | The store has no such product |
| `ERR_PURCHASES_ALREADY_OWNED` | The product is already owned |
| `ERR_PURCHASES_NOT_OWNED` | The purchase is unknown or already finished |
| `ERR_PURCHASES_PAYMENT_INVALID` | The store rejected the payment |
| `ERR_PURCHASES_NOT_ALLOWED` | Not allowed on this device or account |
| `ERR_PURCHASES_NETWORK` | The store connection failed |
| `ERR_PURCHASES_INVALID_ARGUMENT` | Empty ids, zero quantity, zero timeout, or consuming a non-consumable |
| `ERR_PURCHASES_BACKEND` | Any other store failure |

In Rust, `PurchasesError::status()` also carries the raw code for StoreKit errors and for Billing codes the crate does not know.
