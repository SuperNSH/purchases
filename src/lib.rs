pub mod android;
pub mod apple;

mod backend;
mod bounded;
#[cfg(any(test, nsh_storekit, target_os = "android"))]
mod calls;
mod entitlements;
mod error;
mod fake;
mod model;
#[cfg(any(test, target_os = "windows"))]
mod msstore;
mod native;
mod options;
mod platform;
mod purchases;
#[cfg(any(test, nsh_storekit, target_os = "android"))]
mod wire;

use nsh_core::prelude::*;

pub use backend::{Backend, BackendFuture};
pub use entitlements::{Entitlements, EntitlementsState, use_entitlements};
pub use error::{ErrorKind, PurchasesError};
pub use fake::FakeBackend;
pub use model::{Entitlement, Product, ProductKind, Purchase, PurchaseState};
pub use native::{NativePurchaseOptions, NativePurchases};
pub use options::PurchaseOptions;
pub use purchases::Purchases;

#[native_module("nsh-purchases/native")]
fn native(registry: &mut Registry) {
    registry.class::<NativePurchases>();
}
