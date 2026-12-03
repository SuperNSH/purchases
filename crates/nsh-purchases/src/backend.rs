use std::{future::Future, pin::Pin};

use crate::{
    error::PurchasesError,
    model::{Entitlement, Product, Purchase},
    options::PurchaseOptions,
};

pub type BackendFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub trait Backend: Send + Sync {
    fn is_available(&self) -> BackendFuture<'_, Result<bool, PurchasesError>>;

    fn initialize(&self) -> BackendFuture<'_, Result<(), PurchasesError>>;

    fn products(&self, ids: &[String]) -> BackendFuture<'_, Result<Vec<Product>, PurchasesError>>;

    fn purchase(
        &self,
        product_id: &str,
        options: &PurchaseOptions,
    ) -> BackendFuture<'_, Result<Purchase, PurchasesError>>;

    fn finish(&self, purchase: &Purchase) -> BackendFuture<'_, Result<(), PurchasesError>>;

    fn consume(&self, purchase: &Purchase) -> BackendFuture<'_, Result<(), PurchasesError>>;

    fn restore(&self) -> BackendFuture<'_, Result<Vec<Purchase>, PurchasesError>>;

    fn pending(&self) -> BackendFuture<'_, Result<Vec<Purchase>, PurchasesError>>;

    fn entitlements(&self) -> BackendFuture<'_, Result<Vec<Entitlement>, PurchasesError>>;

    fn country_code(&self) -> BackendFuture<'_, Result<String, PurchasesError>>;

    fn cancel(&self);
}
