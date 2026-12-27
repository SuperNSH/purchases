use std::{
    future::Future,
    pin::Pin,
    sync::{Arc, OnceLock},
};

use crate::{
    Backend, BackendFuture, Entitlement, ErrorKind, Product, ProductKind, Purchase,
    PurchaseOptions, PurchaseState, PurchasesError,
    bounded::{QUERY, SHEET, SIGN_IN, answered},
};

type HostFuture<T> = Pin<Box<dyn Future<Output = Result<T, StoreKitCode>> + Send>>;

#[derive(Clone, Debug, PartialEq)]
pub struct StoreKitCode {
    pub raw: i64,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StoreKitProduct {
    pub id: String,
    pub title: String,
    pub description: String,
    pub display_price: String,
    pub currency_code: Option<String>,
    pub kind: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StoreKitPurchase {
    pub transaction_id: String,
    pub product_id: String,
    pub state: i64,
    pub json_receipt: String,
    pub purchased_at_ms: Option<u64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StoreKitEntitlement {
    pub product_id: String,
    pub active: bool,
    pub expires_at_ms: Option<u64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PurchaseRequest {
    pub product_id: String,
    pub quantity: u32,
    pub application_username: Option<String>,
}

pub struct StoreKitHost {
    pub products: Arc<dyn Fn(Vec<String>) -> HostFuture<Vec<StoreKitProduct>> + Send + Sync>,
    pub purchase: Arc<dyn Fn(PurchaseRequest) -> HostFuture<StoreKitPurchase> + Send + Sync>,
    pub finish: Arc<dyn Fn(String) -> HostFuture<()> + Send + Sync>,
    pub restore: Arc<dyn Fn() -> HostFuture<Vec<StoreKitPurchase>> + Send + Sync>,
    pub unfinished: Arc<dyn Fn() -> HostFuture<Vec<StoreKitPurchase>> + Send + Sync>,
    pub entitlements: Arc<dyn Fn() -> HostFuture<Vec<StoreKitEntitlement>> + Send + Sync>,
    pub storefront: Arc<dyn Fn() -> HostFuture<String> + Send + Sync>,
    pub cancel: fn(),
}

static HOST: OnceLock<Arc<StoreKitHost>> = OnceLock::new();

pub fn install_host(host: StoreKitHost) {
    let _ = HOST.set(Arc::new(host));
}

pub fn native_backend() -> Option<Arc<dyn Backend>> {
    #[cfg(nsh_storekit)]
    let host = HOST
        .get()
        .cloned()
        .unwrap_or_else(crate::platform::storekit::host);
    #[cfg(not(nsh_storekit))]
    let host = HOST.get()?.clone();
    Some(Arc::new(NativeBackend { host }))
}

const KIND_CONSUMABLE: i64 = 0;
const KIND_NON_CONSUMABLE: i64 = 1;
const KIND_SUBSCRIPTION: i64 = 2;

const STATE_PENDING: i64 = 0;
const STATE_PURCHASED: i64 = 1;
const STATE_RESTORED: i64 = 2;

pub const UNKNOWN: i64 = 0;
pub const CLIENT_INVALID: i64 = 1;
pub const PAYMENT_CANCELLED: i64 = 2;
pub const PAYMENT_INVALID: i64 = 3;
pub const PAYMENT_NOT_ALLOWED: i64 = 4;
pub const PRODUCT_NOT_AVAILABLE: i64 = 5;
pub const CLOUD_PERMISSION_DENIED: i64 = 6;
pub const CLOUD_NETWORK_FAILED: i64 = 7;
pub const CLOUD_REVOKED: i64 = 8;
pub const TRANSACTION_NOT_FOUND: i64 = -1;
pub const INVALID_REQUEST: i64 = -2;

fn map_code(code: StoreKitCode) -> PurchasesError {
    let kind = match code.raw {
        CLIENT_INVALID | PAYMENT_NOT_ALLOWED | CLOUD_PERMISSION_DENIED | CLOUD_REVOKED => {
            ErrorKind::NotAllowed
        }
        PAYMENT_CANCELLED => ErrorKind::Cancelled,
        PAYMENT_INVALID => ErrorKind::PaymentInvalid,
        PRODUCT_NOT_AVAILABLE => ErrorKind::ProductNotFound,
        CLOUD_NETWORK_FAILED => ErrorKind::Network,
        TRANSACTION_NOT_FOUND => ErrorKind::NotOwned,
        INVALID_REQUEST => ErrorKind::InvalidArgument,
        _ => ErrorKind::Backend,
    };
    PurchasesError::new(kind).with_status(code.raw)
}

fn map_kind(kind: i64) -> Result<ProductKind, PurchasesError> {
    match kind {
        KIND_CONSUMABLE => Ok(ProductKind::Consumable),
        KIND_NON_CONSUMABLE => Ok(ProductKind::NonConsumable),
        KIND_SUBSCRIPTION => Ok(ProductKind::Subscription),
        other => Err(PurchasesError::new(ErrorKind::Backend).with_status(other)),
    }
}

fn map_state(state: i64) -> Result<PurchaseState, PurchasesError> {
    match state {
        STATE_PENDING => Ok(PurchaseState::Pending),
        STATE_PURCHASED => Ok(PurchaseState::Purchased),
        STATE_RESTORED => Ok(PurchaseState::Restored),
        other => Err(PurchasesError::new(ErrorKind::Backend).with_status(other)),
    }
}

fn map_product(raw: StoreKitProduct) -> Result<Product, PurchasesError> {
    if raw.id.is_empty() {
        return Err(PurchasesError::new(ErrorKind::Backend));
    }
    Ok(Product {
        id: raw.id,
        title: raw.title,
        description: raw.description,
        price: raw.display_price,
        currency_code: raw.currency_code,
        kind: map_kind(raw.kind)?,
    })
}

fn map_purchase(raw: StoreKitPurchase) -> Result<Purchase, PurchasesError> {
    if raw.transaction_id.is_empty() || raw.product_id.is_empty() {
        return Err(PurchasesError::new(ErrorKind::Backend));
    }
    let state = map_state(raw.state)?;
    if raw.json_receipt.is_empty() && !matches!(state, PurchaseState::Pending) {
        return Err(PurchasesError::new(ErrorKind::Backend));
    }
    Ok(Purchase {
        id: raw.transaction_id,
        product_id: raw.product_id,
        state,
        receipt: raw.json_receipt,
        purchased_at_ms: raw.purchased_at_ms,
    })
}

fn map_entitlement(raw: StoreKitEntitlement) -> Result<Entitlement, PurchasesError> {
    if raw.product_id.is_empty() {
        return Err(PurchasesError::new(ErrorKind::Backend));
    }
    Ok(Entitlement {
        product_id: raw.product_id,
        active: raw.active,
        expires_at_ms: raw.expires_at_ms,
    })
}

struct NativeBackend {
    host: Arc<StoreKitHost>,
}

impl Backend for NativeBackend {
    fn is_available(&self) -> BackendFuture<'_, Result<bool, PurchasesError>> {
        Box::pin(async { Ok(true) })
    }

    fn initialize(&self) -> BackendFuture<'_, Result<(), PurchasesError>> {
        Box::pin(async { Ok(()) })
    }

    fn products(&self, ids: &[String]) -> BackendFuture<'_, Result<Vec<Product>, PurchasesError>> {
        let host = self.host.clone();
        let ids = ids.to_vec();
        Box::pin(async move {
            let raws = answered(QUERY, (host.products)(ids), map_code).await?;
            raws.into_iter()
                .map(map_product)
                .collect::<Result<Vec<Product>, PurchasesError>>()
        })
    }

    fn purchase(
        &self,
        product_id: &str,
        options: &PurchaseOptions,
    ) -> BackendFuture<'_, Result<Purchase, PurchasesError>> {
        let host = self.host.clone();
        let request = PurchaseRequest {
            product_id: product_id.to_owned(),
            quantity: options.quantity,
            application_username: options.application_username.clone(),
        };
        Box::pin(async move {
            let raw = answered(SHEET, (host.purchase)(request), map_code).await?;
            map_purchase(raw)
        })
    }

    fn finish(&self, purchase: &Purchase) -> BackendFuture<'_, Result<(), PurchasesError>> {
        let host = self.host.clone();
        let transaction_id = purchase.id.clone();
        Box::pin(async move { answered(QUERY, (host.finish)(transaction_id), map_code).await })
    }

    fn consume(&self, purchase: &Purchase) -> BackendFuture<'_, Result<(), PurchasesError>> {
        let host = self.host.clone();
        let product_id = purchase.product_id.clone();
        let transaction_id = purchase.id.clone();
        Box::pin(async move {
            let asked = (host.products)(vec![product_id.clone()]);
            let raws = answered(QUERY, asked, map_code).await?;
            let kind = match raws.into_iter().find(|raw| raw.id == product_id) {
                Some(raw) => raw.kind,
                None => return Err(PurchasesError::new(ErrorKind::ProductNotFound)),
            };
            match kind {
                KIND_CONSUMABLE => {}
                KIND_NON_CONSUMABLE | KIND_SUBSCRIPTION => {
                    return Err(PurchasesError::new(ErrorKind::InvalidArgument));
                }
                other => return Err(PurchasesError::new(ErrorKind::Backend).with_status(other)),
            }
            answered(QUERY, (host.finish)(transaction_id), map_code).await
        })
    }

    fn restore(&self) -> BackendFuture<'_, Result<Vec<Purchase>, PurchasesError>> {
        let host = self.host.clone();
        Box::pin(async move {
            let raws = answered(SIGN_IN, (host.restore)(), map_code).await?;
            raws.into_iter()
                .map(map_purchase)
                .collect::<Result<Vec<Purchase>, PurchasesError>>()
        })
    }

    fn pending(&self) -> BackendFuture<'_, Result<Vec<Purchase>, PurchasesError>> {
        let host = self.host.clone();
        Box::pin(async move {
            let raws = answered(QUERY, (host.unfinished)(), map_code).await?;
            raws.into_iter()
                .map(map_purchase)
                .collect::<Result<Vec<Purchase>, PurchasesError>>()
        })
    }

    fn entitlements(&self) -> BackendFuture<'_, Result<Vec<Entitlement>, PurchasesError>> {
        let host = self.host.clone();
        Box::pin(async move {
            let raws = answered(QUERY, (host.entitlements)(), map_code).await?;
            raws.into_iter()
                .map(map_entitlement)
                .collect::<Result<Vec<Entitlement>, PurchasesError>>()
        })
    }

    fn country_code(&self) -> BackendFuture<'_, Result<String, PurchasesError>> {
        let host = self.host.clone();
        Box::pin(async move {
            let code = answered(QUERY, (host.storefront)(), map_code).await?;
            if code.is_empty() {
                return Err(PurchasesError::new(ErrorKind::Backend));
            }
            Ok(code)
        })
    }

    fn cancel(&self) {
        (self.host.cancel)()
    }
}
