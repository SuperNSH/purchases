---
title: Connect a Store
summary: Register the StoreKit or Play Billing calls that the crate needs before it can sell anything.
---

## Why this step exists

The crate maps store results to its own types and error codes. It does not call StoreKit or BillingClient itself. You give it those calls as a `StoreKitHost` or a `BillingHost`, written in Rust over your own native code. This repo has no ready-made host.

## Register early

Call `install_host` before the first `Purchases::new()`, or before the first TSX `new Purchases()`. The default backend is picked once and then reused. Only the first registered host counts.

A StoreKit host looks like this. Each closure here fails, so replace the bodies with your own calls.

```rust
use std::{future::Future, pin::Pin, sync::Arc};

use nsh_purchases::apple::{PurchaseRequest, StoreKitCode, StoreKitHost, install_host};

type HostFuture<T> = Pin<Box<dyn Future<Output = Result<T, StoreKitCode>> + Send>>;

fn unimplemented_call<T: Send + 'static>() -> HostFuture<T> {
    Box::pin(async {
        Err(StoreKitCode {
            raw: 0,
            message: "not implemented".to_owned(),
        })
    })
}

fn ignore_cancel() {}

pub fn register_store() {
    install_host(StoreKitHost {
        products: Arc::new(|_ids: Vec<String>| unimplemented_call()),
        purchase: Arc::new(|_request: PurchaseRequest| unimplemented_call()),
        finish: Arc::new(|_transaction_id: String| unimplemented_call()),
        restore: Arc::new(unimplemented_call),
        unfinished: Arc::new(unimplemented_call),
        entitlements: Arc::new(unimplemented_call),
        storefront: Arc::new(unimplemented_call),
        cancel: ignore_cancel,
    });
}
```

`BillingHost` has the same shape, with `connect`, `acknowledge`, `consume` and `country_code` in place of `finish` and `storefront`. Each call takes one argument, and `()` when there is nothing to pass. `cancel` is the exception: it takes none.

The crate checks the product kind in `consume` only while the purchase is still in `unfinished`. After that, it calls your host's `consume` for any purchase.

## Values your host returns

| Field | StoreKit host | Billing host |
| --- | --- | --- |
| Product `kind` | 0 consumable, 1 non-consumable, 2 subscription | the same |
| Purchase `state` | 0 pending, 1 purchased, 2 restored | 1 purchased, 2 pending |
| Receipt | `json_receipt`, required unless pending | `receipt`, required |
| Purchase id | `transaction_id` | `purchase_token` |

An unknown kind or state becomes `ERR_PURCHASES_BACKEND`.

StoreKit error codes 1 to 7 map to invalid argument, cancelled, payment invalid, not allowed, network, not allowed and not allowed. Billing codes are exported as constants from `nsh_purchases::android`, such as `USER_CANCELED` and `ITEM_ALREADY_OWNED`.

## Your own backend instead

You can skip the bridges. Rust takes any `Backend` through `Purchases::with_backend`. TSX takes any `PurchasesBackend` through `new Purchases({ backend })`.

Sources: [src/apple.rs](https://github.com/SuperNSH/purchases/blob/master/src/apple.rs) and [src/android.rs](https://github.com/SuperNSH/purchases/blob/master/src/android.rs).
