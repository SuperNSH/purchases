# nsh-purchases

In-app purchases for [Native Shell](https://nsh.dev) apps in Rust and in TSX: products, purchases, restores and entitlements over StoreKit 2, Play Billing and the Microsoft Store.

What it does:

- Lists products, buys them, finishes or consumes them, restores past purchases, and reads pending purchases and entitlements through one API in Rust and one in TSX.
- Runs one purchase at a time. A second purchase while one is running is refused with `ERR_PURCHASES_IN_PROGRESS`; queries keep working.
- Resolves every operation exactly once: a purchase succeeds, fails with a coded error, or is cancelled. A cancel or timeout frees the gate, and a late answer from the store is dropped.
- Returns entitlements from the store as the authority on what the user owns, never from a local receipt cache. Receipts are passed through raw; validation stays in the app.
- Maps store failures to stable `ERR_PURCHASES_*` codes, and carries the raw store status where there was one.
- Bounds every store call: 60 seconds for queries, 5 minutes for `restore`, 30 minutes for a purchase sheet. Past that the call fails with `ERR_PURCHASES_TIMEOUT`.
- Ships an in-memory fake store for the demo and the tests, so nothing here needs a store account.

`docs/goals.md` is the contract, `docs/parity.md` maps each reference API to this one, and `docs/decisions.md` records the trade-offs.

## Install

In the app's directory:

```sh
nsh add nsh-purchases
```

Needs NSH 0.11.1 or later.

The TSX imports are `nsh-purchases`, `nsh-purchases/rust` and `nsh-purchases/memory`.

## Try the demo

The demo in `examples/demo` shows the whole API on the in-memory fake store — no real store, no real money: the three fixture products, one of each kind; a purchase sheet you answer as a store would (approve, approve as pending, cancel, decline, already owned, or cancel from the app); the pending queue with finish and consume; restore; and entitlements with the subscription's expiry. Open it on the web at https://supernsh.github.io/purchases/, or download a build of the latest `master`:

| Platform | Download |
|---|---|
| macOS (Apple silicon) | [purchases-demo-macos-arm64.zip](https://github.com/SuperNSH/purchases/releases/latest/download/purchases-demo-macos-arm64.zip) |
| macOS (Intel) | [purchases-demo-macos-x86_64.zip](https://github.com/SuperNSH/purchases/releases/latest/download/purchases-demo-macos-x86_64.zip) |
| Linux x86_64 | [purchases-demo-linux-x86_64.tar.gz](https://github.com/SuperNSH/purchases/releases/latest/download/purchases-demo-linux-x86_64.tar.gz) |
| Linux arm64 | [purchases-demo-linux-arm64.tar.gz](https://github.com/SuperNSH/purchases/releases/latest/download/purchases-demo-linux-arm64.tar.gz) |
| Windows x86_64 | [purchases-demo-windows-x86_64.zip](https://github.com/SuperNSH/purchases/releases/latest/download/purchases-demo-windows-x86_64.zip) |
| Windows arm64 | [purchases-demo-windows-arm64.zip](https://github.com/SuperNSH/purchases/releases/latest/download/purchases-demo-windows-arm64.zip) |
| iOS simulator | [purchases-demo-ios-simulator.zip](https://github.com/SuperNSH/purchases/releases/latest/download/purchases-demo-ios-simulator.zip) |
| Android (arm64) | [purchases-demo-android.apk](https://github.com/SuperNSH/purchases/releases/latest/download/purchases-demo-android.apk) |
| Web (static site) | [purchases-demo-web.tar.gz](https://github.com/SuperNSH/purchases/releases/latest/download/purchases-demo-web.tar.gz) |

- **macOS:** the app is signed ad hoc, not notarized, and needs macOS 14 or later. macOS quarantines what a browser downloads, so clear that before opening it: `xattr -dr com.apple.quarantine <the unzipped .app>`.
- **iOS simulator:** an arm64 simulator build, so it needs Xcode with an iOS simulator runtime on an Apple silicon Mac. Unzip it and install it on a booted simulator with `xcrun simctl install booted <the unzipped .app>`, or drag the `.app` onto the simulator window.

## Install and use it in Rust

Add the crate to `Cargo.toml`:

```toml
[dependencies]
nsh-purchases = "0.6"
```

```rust
use nsh_purchases::{PurchaseOptions, Purchases};

async fn buy(purchases: &Purchases) -> Result<(), nsh_purchases::PurchasesError> {
    purchases.initialize().await?;
    let ids = ["pro_unlock".to_owned()];
    let products = purchases.products(&ids).await?;
    println!("{:?}", products);

    let purchase = purchases.purchase("pro_unlock", PurchaseOptions::default()).await?;
    purchases.finish(&purchase).await?;
    Ok(())
}
```

`Purchases::new()` uses the platform's store. Where there is none, `is_available()` answers `false` and `initialize()` fails with `ERR_PURCHASES_NOT_AVAILABLE`. `Purchases::with_backend(Arc::new(FakeBackend::new()))` runs the same API against the fake store in tests.

On Android and Windows the store opens its sheet over your window, so call `purchase` from a task of the NSH runtime (`spawn` in a component).

A plain Cargo program on macOS (not built by `nsh`) that depends on this crate must set `MACOSX_DEPLOYMENT_TARGET` to 12.0 or later, or it stops at launch looking for `libswift_Concurrency.dylib`. See [examples/rust-app/.cargo/config.toml](examples/rust-app/.cargo/config.toml).

## Install and use it in TSX

After `nsh add nsh-purchases`, import as below. From a local checkout instead, add a path dependency in the app's `nsh.json`:

```json
{
  "name": "My app",
  "id": "com.example.app",
  "version": "0.1.0",
  "build": 1,
  "entry": "App.tsx",
  "dependencies": {
    "nsh-purchases": { "path": "path/to/purchases" }
  }
}
```

```tsx
import { Purchases } from "nsh-purchases";
import { rustBackend } from "nsh-purchases/rust";

const purchases = new Purchases({ backend: rustBackend() });
await purchases.initialize();
const products = await purchases.products(["pro_unlock"]);
const purchase = await purchases.purchase("pro_unlock");
await purchases.finish(purchase);
```

`memoryBackend()` from `nsh-purchases/memory` is the fake store: it lists three fixture products, records what the app asks, and waits for `finishPurchase(...)` to answer a purchase as a real store would. `examples/tsx-app` uses it in the `nsh test` suite, and `examples/demo` uses it for the user-facing demo.

## Platform support

| Platform | Store | What the app needs |
|---|---|---|
| iOS 15+, macOS 12+ | StoreKit 2, built in | Products in App Store Connect |
| Android | Play Billing, built in | The Play Billing Library, products in Play Console |
| Windows 10 1809+ | Microsoft Store, built in | An MSIX package, add-ons in Partner Center |
| Linux, web | None | Store calls fail with `ERR_PURCHASES_NOT_AVAILABLE` |

Builds and passes tests in CI. Not yet tried on a real device or against a real store account: no real product has been listed, bought, restored or refunded with this crate. [Set up the stores](site-docs/guides/store-host.md) has the steps and each store's limits.

You can still replace a built-in store: register your own calls with `apple::install_host` or `android::install_host`, or pass any `Backend` to `Purchases::with_backend`.

### Android

The Play Billing Library is under Google's Android SDK licence, so this crate does not ship it. Add it to the app once, with [nsh-native-deps](https://github.com/SuperNSH/native-deps):

```sh
cargo install nsh-native-deps
nsh-native-deps android add com.android.billingclient:billing:9.2.1
nsh-native-deps android add org.jetbrains.kotlin:kotlin-stdlib-jdk7:1.8.22
nsh-native-deps android add org.jetbrains.kotlin:kotlin-stdlib-jdk8:1.8.22
```

The two Kotlin lines are needed: the library's dependencies ask for old copies of those files, which repeat classes of the newer standard library, and `nsh package` stops. Without the Billing Library `isAvailable()` answers `false`.

Google refunds a purchase that is not acknowledged within three days. `finish` acknowledges and `consume` consumes. Call `pending()` at every start and finish what it returns, so a purchase cut off by a crash is not refunded.

### Linux and web

Linux desktops have no system service for in-app purchases: the [desktop portals](https://flatpak.github.io/xdg-desktop-portal/docs/api-reference.html) offer none. A browser has no app store. The [Digital Goods API](https://github.com/WICG/digital-goods) reaches a store only from a web app installed from that store, which NSH's web build is not. For both, sell through your own server and pass a `Backend`, or hide the store.

## Layout

- `src/`: the Rust crate: facade, error type, entitlements hook, store models, the fake backend, the native module, and the three store backends.
- `swift/`: the StoreKit 2 bridge, compiled by `build.rs` on Apple targets.
- `android/`: the Play Billing bridge in Java, and the jar NSH adds to the app. `scripts/build-jar.sh` rebuilds it.
- `tsx/`: the TypeScript module (`index.ts`, `purchases.ts`, `errors.ts`, `entitlements.ts`, `store.ts`, `options.ts`, `backend.ts`, `memory.ts`, `rust.ts`).
- `tests/`: Rust integration tests.
- `examples/demo/`: the user-facing demo, packaged for all nine targets, with its UI test.
- `examples/tsx-app/`: the TSX example and pure `nsh test` suite.
- `examples/rust-app/`: the Rust example and `nsh_testing::Headless` test.
- `examples/store-smoke/`: the app CI runs on an Android emulator and the iOS simulator to call the built-in stores.
- `docs/`: `goals.md`, `decisions.md`, `parity.md`, `brief.md`, and `audit.md`.

## What CI does, and what it does not

CI runs on every push to `master` and on pull requests:

- **Format**: `cargo fmt --all -- --check` for the root crate and `examples/rust-app`.
- **Rust** on Linux, macOS and Windows: Clippy with `-D warnings` over all targets, the test suite for `nsh-purchases`, and the Rust example checked and tested. On macOS the tests call StoreKit through the Swift bridge. On Windows one test runs from a registered package and calls the Microsoft Store. It has no published app, so it only shows that the store answers.
- **iOS simulator**, in the macOS job: the smoke app is packaged, installed and run. StoreKit answers its queries with no products.
- **Android library**: the committed jar matches its Java sources.
- **Android emulator**, API 30 and API 35: the smoke app is packaged with the Play Billing Library and run. These images have no Play Store, so it shows that the bridge loads and reports `ERR_PURCHASES_NOT_AVAILABLE`.
- **Package**: `scripts/publish-crates.sh verify` and `scripts/check-nsh-add.sh`, which installs the packaged `.crate` into a fresh TSX app with `nsh add --path`, checks all three exports, and proves a misspelled import fails.
- **Cross-check** for Android and wasm: Clippy for each target, which compiles each platform's code. Clippy for iOS and the iOS simulator runs in the macOS Rust job.
- **TypeScript**: `nsh check`, `nsh build` with no warnings, and `nsh test` in `examples/tsx-app`, plus `nsh check` and `nsh test` in `examples/demo`.
- **Demo**, on `master` only (or manual dispatch with `demo: true`): NSH 0.11.1 is installed with its official installer, `examples/demo` is packaged for macOS, Linux and Windows (x86_64 and arm64), the iOS simulator, Android and web, and the `latest` release is replaced with those nine builds.
- **Pages**, on `master` only: the demo's web build is deployed to GitHub Pages at https://supernsh.github.io/purchases/.

No job signs in to a store, lists a real product or makes a purchase. A purchase sheet has never been opened in CI. [docs/parity.md](docs/parity.md) tracks the evidence.

## Development

Nothing builds or tests on a developer's machine. Compile, test and package in CI, and read the results with `gh run`. `cargo fmt` and `cargo metadata` are the only local commands the repo expects.

## License

MIT, as in [LICENSE](LICENSE).
