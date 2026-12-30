# Changelog

## [0.6.1] - 2026-12-30

- Require NSH 0.12.0.

## [0.6.0] - 2026-12-28

### Added

- Built-in stores: StoreKit 2 on iOS 15 and macOS 12 or newer, Play Billing on Android, and the Microsoft Store on Windows. Before this release an app had to bring its own store host; one that does still replaces the built-in store.
- Android needs the Play Billing Library, which the app adds with `nsh-native-deps` (the README has the commands). Windows needs an MSIX package that the Microsoft Store knows.
- Time limits on every store call: 60 seconds for a query, 5 minutes for `restore`, 30 minutes for a purchase. After that the call fails with `ERR_PURCHASES_TIMEOUT`.
- `ProductKind::OneTime` (`"oneTime"` in TSX) for one-time products on Google Play, where Play does not say whether a product is consumable. Both `consume` and `finish` accept it.
- The StoreKit error numbers as constants in `nsh_purchases::apple`, and `FakeBackend::set_products`.

### Changed

- Breaking: StoreKit error numbers now follow Apple's `SKErrorCode`. A custom `StoreKitHost` that used the old numbers must be updated.
- Breaking: `ProductKind` has a new variant, and the TSX `ProductKind` a new string.
- On Android, `restore` reports `restored` instead of `purchased`.
- The timeout message is "The store did not answer in time. Try again."

### Not tested

- No real purchase has been made with this release. Listing a real product, buying, acknowledging, consuming and restoring need store accounts and devices. The tests cover every mapping, and that each built-in store answers.

## [0.5.0] - 2026-12-27

- Require NSH 0.11.1.

## [0.4.0] - 2026-12-24

- Require NSH 0.11.0.

## [0.3.0] - 2026-12-18

- Require NSH 0.10.0.

## [0.2.0] - 2026-12-09

- Require NSH 0.9.
- CI run [48341539136](https://github.com/SuperNSH/purchases/actions/runs/48341539136) passed every Linux, Windows, Android and web job; with GitHub's macOS runners unavailable, the macOS and iOS jobs' commands passed locally on 2026-12-09.

## [0.1.0] - 2026-11-24

- First release on crates.io.
