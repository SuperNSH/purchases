# Decisions

Each entry says what was chosen and why. `docs/goals.md` lists the goals, the error codes and the edge cases; `docs/parity.md` lists what each reference API does here.

## The reference repositories

The brief names four repos to clone into `.refs/` (read-only, git-ignored). Three cloned as named. The fourth, `hyochan/react-native-iap`, is archived and read-only: development moved to the OpenIAP monorepo, so its canonical source is `hyodotdev/openiap` (`libraries/react-native-iap`), which was cloned alongside the archive. All four sources are read from `.refs/`.

- `flutter/packages` — sparse clone of `packages/in_app_purchase` with its platform packages.
- `hyochan/react-native-iap` — the archived repo, with `hyodotdev/openiap` as the canonical continuation.
- `longbridge/nsh` — Native Shell main: the Rust crates and TSX typings this library wraps.
- `SuperNSH/biometrics` — the org layout, API naming and error-code style this repo follows.

## NSH 0.12.0

The crate builds against `nsh-core` 0.12.0 from crates.io, and CI installs the 0.12.0 CLI (`NSH_VERSION: v0.10.1`), so no unreleased `main` feature is required. The pin has moved since 0.4.0 without a source change, and to 0.10.1 on 2026-12-18.

## Native StoreKit 2 and Play Billing, no hosted service

The brief's recommended path. RevenueCat is rejected: it is a hosted service and this repo's premise is purchases without a backend.

## The store bridges are built in

Up to 0.5.0 the Apple and Android backends only declared callbacks for a host to register, and no host existed, so no app could sell anything. The crate now makes the calls itself: Swift for StoreKit 2 (its API is Swift only), Java for Play Billing, and the `windows` crate for the Microsoft Store.

The callback types stay (`apple::StoreKitHost`, `android::BillingHost`). A registered host replaces the built-in bridge, and the mapping tests use mock hosts, so every mapping is tested on every runner.

## The app adds the Play Billing Library

It is under the Android Software Development Kit License, not MIT or Apache, so the crate does not ship or vendor it. The bridge jar is compiled against it and loaded only when the app has it.

## One-time products have their own kind

Play does not record whether a one-time product is consumable. Calling it non-consumable would make `consume` refuse coins, and calling it consumable would be a guess. `ProductKind::OneTime` lets the app choose `consume` or `finish`.

## Every store call has a bound

60 seconds for queries, 5 minutes for restore (it can ask for a password), 30 minutes for a purchase sheet. A store that never answers must not leave a call open.

## Platforms

Apple (iOS and macOS), Android and Windows. Linux and the web get the unsupported backend: neither has a system store an NSH app can use.

## Cancels are errors, pending is not

A cancel resolves the call with `ERR_PURCHASES_CANCELLED`: the user chose to stop, and the call still resolves exactly once. Pending is the exception — a purchase awaiting approval resolves `Ok` with a pending state because nothing failed, and `pending()` surfaces unfinished purchases later.
