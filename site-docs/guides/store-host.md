---
title: Set Up the Stores
summary: What StoreKit, Play Billing and the Microsoft Store each need before an app can sell, and where they differ.
---

## What is built in

The crate calls StoreKit 2, Play Billing and Windows.Services.Store itself. You create the products in each store's console and use their ids in `products` and `purchase`.

Builds and passes tests in CI. Not yet tried on a real device or against a real store account.

Linux and the web have no store. Every store call there fails with `ERR_PURCHASES_NOT_AVAILABLE`. The [desktop portals](https://flatpak.github.io/xdg-desktop-portal/docs/api-reference.html) offer no purchase service, and the browser's [Digital Goods API](https://github.com/WICG/digital-goods) works only for web apps installed from a store.

## Apple: iOS and macOS

- Needs iOS 15 or macOS 12 at run time, and Xcode's Swift compiler at build time.
- Create the products in App Store Connect. StoreKit sells to an app from the App Store, TestFlight, the sandbox or an Xcode StoreKit configuration.
- `applicationUsername` must be a UUID. It becomes the transaction's `appAccountToken`. Other text fails with `ERR_PURCHASES_INVALID_ARGUMENT`.
- The receipt is the transaction's signed JWS. Verify it on your server.
- A purchase waiting for approval resolves with state `pending`, id `pending:<productId>` and an empty receipt. The real transaction appears in `pending()` once approved.
- StoreKit's sheet cannot be closed by code. If you cancel and the user still pays, the transaction stays in `pending()`.
- `countryCode()` returns StoreKit's three-letter code, such as `USA`. Android and Windows return two letters.
- Revoked and refunded transactions are finished for you and grant nothing.

A plain Cargo program on macOS must set `MACOSX_DEPLOYMENT_TARGET` to 12.0 or later. Apps built by `nsh` already do.

## Android: Play Billing

Add the Play Billing Library to the app. The crate does not ship it, because it is under Google's Android SDK licence.

```bash
cargo install nsh-native-deps
nsh-native-deps android add com.android.billingclient:billing:9.2.1
nsh-native-deps android add org.jetbrains.kotlin:kotlin-stdlib-jdk7:1.8.22
nsh-native-deps android add org.jetbrains.kotlin:kotlin-stdlib-jdk8:1.8.22
```

The two Kotlin lines are needed: the library's dependencies ask for old copies of those files, which repeat classes of the newer standard library, and `nsh package` stops.

- Without the library, or on a device without Google Play, the store is not available.
- Create the products in Play Console and publish the app to a test track.
- **Three days:** Google refunds a purchase you do not acknowledge. `finish` acknowledges, `consume` consumes. Run `pending()` at every start.
- Never finish a `pending` purchase. Play refuses it. It comes back from `pending()` as `purchased` once paid.
- Play does not say whether a one-time product is consumable, so its `kind` is `oneTime`. Your app chooses: `consume` to sell it again, `finish` to keep it.
- `quantity` must be 1. Play asks for quantity in its own sheet. The crate does not report that quantity, so leave multi-quantity off in Play Console.
- A subscription is bought with its base plan, or its first offer. Upgrades, downgrades and choosing an offer are not supported.
- The purchase id is the purchase token. Your server verifies it with the Google Play Developer API. The receipt is Play's purchase JSON.
- Play does not give the app a subscription's expiry time, so `expiresAtMs` is empty.
- `applicationUsername` is sent as the obfuscated account id. Do not put personal data in it.

## Windows: Microsoft Store

- The app must run from an MSIX package: `nsh package --target windows --format msix`. A `.zip` or installer build has no store, so `isAvailable()` answers `false`.
- Publish the app to the Microsoft Store (`nsh publish windows`) and create add-ons in Partner Center. A package the Store does not know gets `ERR_PURCHASES_NOT_AVAILABLE`.
- A product id is the add-on's product ID from Partner Center. Its 12-character Store ID also works.
- Use **developer-managed** consumables. `consume` reports one unit. For a Store-managed consumable it reports the whole balance.
- A subscription is an add-on the Store marks as a subscription. A durable add-on is `nonConsumable`.
- `quantity` must be 1. `applicationUsername` is ignored.
- The Store has no receipts. A durable purchase carries its license JSON, a consumable an empty string. Verify purchases on your server with the [Microsoft Store services](https://learn.microsoft.com/windows/uwp/monetize/view-and-grant-products-from-a-service).
- `finish` only checks that the user owns the product. The Store needs no acknowledgement.
- `countryCode()` returns the region set in Windows, which can differ from the Store account's market.
- An app running as administrator cannot use the Store.

## Your own store calls

A host replaces the built-in store on Apple or Android. Register it before the first `Purchases::new()`, or the first TSX `new Purchases()`. Only the first host counts.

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

`BillingHost` has the same shape, with `connect`, `acknowledge`, `consume` and `country_code` in place of `finish` and `storefront`. Each call takes one argument, and `()` when there is nothing to pass. `cancel` takes none.

A host's product `kind` is 0 consumable, 1 non-consumable, 2 subscription, or 3 one-time (Billing only). A purchase `state` is 0 pending, 1 purchased, 2 restored for StoreKit, and 1 purchased, 2 pending for Billing. An unknown value becomes `ERR_PURCHASES_BACKEND`. The StoreKit and Billing codes are constants in `nsh_purchases::apple` and `nsh_purchases::android`.

For any other store, pass a `Backend` to `Purchases::with_backend`, or a `PurchasesBackend` to `new Purchases({ backend })`.

Sources: [swift/Bridge.swift](https://github.com/SuperNSH/purchases/blob/master/swift/Bridge.swift), [PurchasesBridge.java](https://github.com/SuperNSH/purchases/blob/master/android/src/dev/supernsh/purchases/PurchasesBridge.java) and [windows.rs](https://github.com/SuperNSH/purchases/blob/master/src/platform/windows.rs).
