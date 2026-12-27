---
title: Rust & TSX API
summary: Public exports of the nsh-purchases crate and TSX modules.
---

## Facade

| TSX (`Purchases`) | Rust (`Purchases`) | Result |
| --- | --- | --- |
| `new Purchases({ backend? })` | `Purchases::new()`, `Purchases::with_backend(Arc<dyn Backend>)` | A facade |
| `isAvailable()` | `is_available()` | boolean |
| `initialize()` | `initialize()` | nothing |
| `products(ids)` | `products(&ids)` | products. Unknown ids are left out by the fake store |
| `purchase(productId, options?)` | `purchase(product_id, options)` | a purchase |
| `finish(purchase)` | `finish(&purchase)` | nothing |
| `consume(purchase)` | `consume(&purchase)` | nothing |
| `restore()` | `restore()` | purchases |
| `pending()` | `pending()` | purchases |
| `entitlements()` | `entitlements()` | entitlements |
| `countryCode()` | `country_code()` | string |
| `cancel()`, returns at once | `cancel().await` | boolean |

TSX methods return promises. Rust methods are `async` and return `Result<_, PurchasesError>`.

## Options

| TSX `PurchaseOptions` | Rust `PurchaseOptions` | Default |
| --- | --- | --- |
| `quantity?` | `quantity: u32` | 1 |
| `applicationUsername?` | `application_username: Option<String>` | none |
| `timeoutMs?` | `timeout: Option<Duration>` | none |

The Rust struct is `#[non_exhaustive]`. Start from `PurchaseOptions::default()` and set fields.

## Data types

| Type | TSX fields | Rust fields |
| --- | --- | --- |
| `Product` | `id`, `title`, `description`, `price`, `currencyCode?`, `kind` | `id`, `title`, `description`, `price`, `currency_code`, `kind` |
| `Purchase` | `id`, `productId`, `state`, `receipt`, `purchasedAtMs?` | `id`, `product_id`, `state`, `receipt`, `purchased_at_ms` |
| `Entitlement` | `productId`, `active`, `expiresAtMs?` | `product_id`, `active`, `expires_at_ms` |
| `ProductKind` | `"consumable"`, `"nonConsumable"`, `"subscription"`, `"oneTime"` | `Consumable`, `NonConsumable`, `Subscription`, `OneTime` |
| `PurchaseState` | `"pending"`, `"purchased"`, `"restored"` | `Pending`, `Purchased`, `Restored` |

## TSX exports

`nsh-purchases`:

- `Purchases`, `PurchasesBackend`
- `PurchasesError` (has `code`), `PurchaseErrorCode`, `purchasesError(code)`, `asPurchasesError(unknown)`
- `PurchaseOptions`, `Product`, `ProductKind`, `Purchase`, `PurchaseState`, `Entitlement`
- `useEntitlements`, `Entitlements`, `EntitlementsState`, `UseEntitlementsOptions`
- `memoryBackend`, `MemoryPurchases`, `MemoryPurchasesConfig`, `rustBackend`

`nsh-purchases/rust`: `rustBackend()`.

`nsh-purchases/memory`: `memoryBackend(config?)`. The config takes `available`, `products` and `storefront`. The result adds `finishPurchase`, `purchasePending`, `purchases`, `finishes`, `consumes`, `restores`, `cancels`, `lastProductIds`, `lastProductId`, `lastOptions`, `setNextPurchaseError` and `setAvailable`.

## Rust exports

Crate root:

- `Purchases`, `PurchaseOptions`, `Product`, `ProductKind`, `Purchase`, `PurchaseState`, `Entitlement`
- `PurchasesError` (`new`, `with_status`, `kind`, `status`, `code`), `ErrorKind` (`code`, `message`)
- `Backend`, `BackendFuture`, `FakeBackend`
- `use_entitlements`, `Entitlements` (`state`, `refresh`), `EntitlementsState` (`Checking`, `Ready`, `Failed`)
- `NativePurchases`, `NativePurchaseOptions`, the class behind the TSX binding

`nsh_purchases::apple`: `install_host`, `native_backend`, `StoreKitHost`, `StoreKitCode`, `StoreKitProduct`, `StoreKitPurchase`, `StoreKitEntitlement`, `PurchaseRequest`.

`nsh_purchases::android`: `install_host`, `native_backend`, `BillingHost`, `BillingCode`, `BillingProduct`, `BillingPurchase`, `BillingEntitlement`, `PurchaseRequest`, and the Billing response, product kind and purchase state constants. `nsh_purchases::apple` also has the StoreKit error code constants.

`FakeBackend` can be scripted with `set_products`, `set_available`, `set_next_purchase_error`, `set_entitlements`, `set_restore_answer` and `finish_purchase`. It can be inspected with `purchase_pending`, `prepared_purchase`, `purchases_started`, `finishes`, `consumes`, `restores`, `cancels`, `product_queries`, `entitlement_reads`, `last_product_ids`, `last_purchase`, `last_finished` and `last_consumed`.

Source: [src/lib.rs](https://github.com/SuperNSH/purchases/blob/master/src/lib.rs) and [tsx/index.ts](https://github.com/SuperNSH/purchases/blob/master/tsx/index.ts).
