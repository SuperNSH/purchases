---
title: Overview & Installation
summary: Products, purchases, restores and entitlements for Native Shell apps in Rust and TSX, over StoreKit 2, Play Billing and the Microsoft Store.
---

## What it is

`nsh-purchases` gives Rust and TSX one API for in-app purchases: list products, buy, finish or consume, restore, read pending purchases and read entitlements. Failures carry stable `ERR_PURCHASES_*` codes.

StoreKit 2, Play Billing and the Microsoft Store are built in. Each needs products set up in its console, and Android and Windows need one more step. See [Set up the stores](/purchases/latest/docs/guides/store-host/).

You can build and test the whole purchase flow with the in-memory fake store.

## Installation

```bash
# TSX
nsh add nsh-purchases

# Rust
cargo add nsh-purchases
```

TSX imports come from `nsh-purchases`, `nsh-purchases/rust` and `nsh-purchases/memory`. The required NSH version is in [nsh.json](https://github.com/SuperNSH/purchases/blob/master/nsh.json).

To use a local checkout in a TSX app, add a path dependency to the app's `nsh.json`:

```json
{
  "dependencies": {
    "nsh-purchases": { "path": "path/to/purchases" }
  }
}
```

## Quick start

This runs against the fake store, so it works on every platform and needs no store account.

```tsx
import { memoryBackend, Purchases, type Product } from "nsh-purchases";

export async function listFakeProducts(): Promise<Product[]> {
  const purchases = new Purchases({ backend: memoryBackend() });
  await purchases.initialize();
  return purchases.products(["pro_unlock", "coins_100"]);
}
```

```rust
use std::sync::Arc;

use nsh_purchases::{FakeBackend, Product, Purchases, PurchasesError};

pub async fn list_fake_products() -> Result<Vec<Product>, PurchasesError> {
    let purchases = Purchases::with_backend(Arc::new(FakeBackend::new()));
    purchases.initialize().await?;
    let ids = vec!["pro_unlock".to_owned(), "coins_100".to_owned()];
    purchases.products(&ids).await
}
```

The fake store lists three products: `pro_unlock` (non-consumable), `coins_100` (consumable) and `pro_monthly` (subscription). To buy from it, see the [basic store screen](/purchases/latest/docs/examples/basic/).

## Platform support

| Platform | Store | What you need |
| --- | --- | --- |
| iOS 15+, macOS 12+ | StoreKit 2 | Products in App Store Connect |
| Android | Play Billing | The Play Billing Library and products in Play Console |
| Windows | Microsoft Store | An MSIX package and add-ons in Partner Center |
| Linux, Web | None | Only the fake store or your own backend works |

## Limits

- Builds and passes tests in CI. Not yet tried on a real device or against a real store account.
- Receipts are passed through as raw strings. Validating them is your app's job.
- One purchase runs at a time. A second call fails with `ERR_PURCHASES_IN_PROGRESS`.
- Offers, promo codes, refunds, store management screens and receipt verification are not in the API. The [parity notes](https://github.com/SuperNSH/purchases/blob/master/docs/parity.md) list what is left out.
- On Web, the Rust `PurchaseOptions::timeout` is ignored. The TSX `timeoutMs` still applies.
