use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, OnceLock};

use crate::backend::{Backend, BackendFuture};
use crate::error::{ErrorKind, PurchasesError};
use crate::model::{Entitlement, Product, ProductKind, Purchase, PurchaseState};
use crate::options::PurchaseOptions;

pub const SERVICE_TIMEOUT: i64 = -3;
pub const FEATURE_NOT_SUPPORTED: i64 = -2;
pub const SERVICE_DISCONNECTED: i64 = -1;
pub const USER_CANCELED: i64 = 1;
pub const SERVICE_UNAVAILABLE: i64 = 2;
pub const BILLING_UNAVAILABLE: i64 = 3;
pub const ITEM_UNAVAILABLE: i64 = 4;
pub const DEVELOPER_ERROR: i64 = 5;
pub const ERROR: i64 = 6;
pub const ITEM_ALREADY_OWNED: i64 = 7;
pub const ITEM_NOT_OWNED: i64 = 8;
pub const NETWORK_ERROR: i64 = 12;

pub const KIND_CONSUMABLE: i64 = 0;
pub const KIND_NON_CONSUMABLE: i64 = 1;
pub const KIND_SUBSCRIPTION: i64 = 2;

pub const PURCHASE_STATE_PURCHASED: i64 = 1;
pub const PURCHASE_STATE_PENDING: i64 = 2;

pub struct BillingCode {
    pub raw: i64,
    pub message: String,
}

fn map_billing_code(code: BillingCode) -> PurchasesError {
    let kind = match code.raw {
        USER_CANCELED => ErrorKind::Cancelled,
        SERVICE_UNAVAILABLE | SERVICE_TIMEOUT | SERVICE_DISCONNECTED | NETWORK_ERROR => {
            ErrorKind::Network
        }
        BILLING_UNAVAILABLE | FEATURE_NOT_SUPPORTED => ErrorKind::NotAvailable,
        ITEM_UNAVAILABLE => ErrorKind::ProductNotFound,
        DEVELOPER_ERROR => ErrorKind::InvalidArgument,
        ERROR => ErrorKind::Backend,
        ITEM_ALREADY_OWNED => ErrorKind::AlreadyOwned,
        ITEM_NOT_OWNED => ErrorKind::NotOwned,
        raw => return PurchasesError::new(ErrorKind::Backend).with_status(raw),
    };
    PurchasesError::new(kind)
}

fn malformed() -> PurchasesError {
    PurchasesError::new(ErrorKind::Backend)
}

type HostFuture<T> = Pin<Box<dyn Future<Output = T> + Send>>;

type HostCall<A, R> = Arc<dyn Fn(A) -> HostFuture<Result<R, BillingCode>> + Send + Sync>;

pub struct BillingProduct {
    pub id: String,
    pub title: String,
    pub description: String,
    pub display_price: String,
    pub currency_code: Option<String>,
    pub kind: i64,
}

#[derive(Clone)]
pub struct BillingPurchase {
    pub purchase_token: String,
    pub product_id: String,
    pub state: i64,
    pub kind: i64,
    pub receipt: String,
    pub purchased_at_ms: Option<u64>,
}

pub struct BillingEntitlement {
    pub product_id: String,
    pub active: bool,
    pub expires_at_ms: Option<u64>,
}

pub struct PurchaseRequest {
    pub product_id: String,
    pub quantity: u32,
    pub application_username: Option<String>,
}

pub struct BillingHost {
    pub connect: HostCall<(), ()>,
    pub products: HostCall<Vec<String>, Vec<BillingProduct>>,
    pub purchase: HostCall<PurchaseRequest, BillingPurchase>,
    pub acknowledge: HostCall<String, ()>,
    pub consume: HostCall<String, ()>,
    pub restore: HostCall<(), Vec<BillingPurchase>>,
    pub unfinished: HostCall<(), Vec<BillingPurchase>>,
    pub entitlements: HostCall<(), Vec<BillingEntitlement>>,
    pub country_code: HostCall<(), String>,
    pub cancel: fn(),
}

static HOST: OnceLock<BillingHost> = OnceLock::new();

pub fn install_host(host: BillingHost) {
    let _ = HOST.set(host);
}

pub fn native_backend() -> Option<Arc<dyn Backend>> {
    HOST.get()
        .map(|_| Arc::new(NativeBackend) as Arc<dyn Backend>)
}

fn product_from_raw(raw: BillingProduct) -> Result<Product, PurchasesError> {
    if raw.id.is_empty() {
        return Err(malformed());
    }
    let kind = match raw.kind {
        KIND_CONSUMABLE => ProductKind::Consumable,
        KIND_NON_CONSUMABLE => ProductKind::NonConsumable,
        KIND_SUBSCRIPTION => ProductKind::Subscription,
        kind => return Err(PurchasesError::new(ErrorKind::Backend).with_status(kind)),
    };
    Ok(Product {
        id: raw.id,
        title: raw.title,
        description: raw.description,
        price: raw.display_price,
        currency_code: raw.currency_code,
        kind,
    })
}

fn purchase_from_raw(raw: BillingPurchase) -> Result<Purchase, PurchasesError> {
    if raw.purchase_token.is_empty() || raw.product_id.is_empty() || raw.receipt.is_empty() {
        return Err(malformed());
    }
    let state = match raw.state {
        PURCHASE_STATE_PURCHASED => PurchaseState::Purchased,
        PURCHASE_STATE_PENDING => PurchaseState::Pending,
        state => return Err(PurchasesError::new(ErrorKind::Backend).with_status(state)),
    };
    Ok(Purchase {
        id: raw.purchase_token,
        product_id: raw.product_id,
        state,
        receipt: raw.receipt,
        purchased_at_ms: raw.purchased_at_ms,
    })
}

fn entitlement_from_raw(raw: BillingEntitlement) -> Result<Entitlement, PurchasesError> {
    if raw.product_id.is_empty() {
        return Err(malformed());
    }
    Ok(Entitlement {
        product_id: raw.product_id,
        active: raw.active,
        expires_at_ms: raw.expires_at_ms,
    })
}

struct NativeBackend;

impl Backend for NativeBackend {
    fn is_available(&self) -> BackendFuture<'_, Result<bool, PurchasesError>> {
        Box::pin(async { Ok(HOST.get().is_some()) })
    }

    fn initialize(&self) -> BackendFuture<'_, Result<(), PurchasesError>> {
        Box::pin(async move {
            let host = HOST
                .get()
                .ok_or_else(|| PurchasesError::new(ErrorKind::NotAvailable))?;
            (host.connect)(()).await.map_err(map_billing_code)
        })
    }

    fn products(&self, ids: &[String]) -> BackendFuture<'_, Result<Vec<Product>, PurchasesError>> {
        let ids = ids.to_vec();
        Box::pin(async move {
            let host = HOST
                .get()
                .ok_or_else(|| PurchasesError::new(ErrorKind::NotAvailable))?;
            let raws = (host.products)(ids).await.map_err(map_billing_code)?;
            raws.into_iter().map(product_from_raw).collect()
        })
    }

    fn purchase(
        &self,
        product_id: &str,
        options: &PurchaseOptions,
    ) -> BackendFuture<'_, Result<Purchase, PurchasesError>> {
        let request = PurchaseRequest {
            product_id: product_id.to_owned(),
            quantity: options.quantity,
            application_username: options.application_username.clone(),
        };
        Box::pin(async move {
            let host = HOST
                .get()
                .ok_or_else(|| PurchasesError::new(ErrorKind::NotAvailable))?;
            let raw = (host.purchase)(request).await.map_err(map_billing_code)?;
            purchase_from_raw(raw)
        })
    }

    fn finish(&self, purchase: &Purchase) -> BackendFuture<'_, Result<(), PurchasesError>> {
        let token = purchase.id.clone();
        Box::pin(async move {
            let host = HOST
                .get()
                .ok_or_else(|| PurchasesError::new(ErrorKind::NotAvailable))?;
            (host.acknowledge)(token).await.map_err(map_billing_code)
        })
    }

    fn consume(&self, purchase: &Purchase) -> BackendFuture<'_, Result<(), PurchasesError>> {
        let token = purchase.id.clone();
        Box::pin(async move {
            let host = HOST
                .get()
                .ok_or_else(|| PurchasesError::new(ErrorKind::NotAvailable))?;
            let unfinished = (host.unfinished)(()).await.map_err(map_billing_code)?;
            if let Some(raw) = unfinished.iter().find(|p| p.purchase_token == token)
                && raw.kind != KIND_CONSUMABLE
            {
                return Err(PurchasesError::new(ErrorKind::InvalidArgument));
            }
            (host.consume)(token).await.map_err(map_billing_code)
        })
    }

    fn restore(&self) -> BackendFuture<'_, Result<Vec<Purchase>, PurchasesError>> {
        Box::pin(async move {
            let host = HOST
                .get()
                .ok_or_else(|| PurchasesError::new(ErrorKind::NotAvailable))?;
            let raws = (host.restore)(()).await.map_err(map_billing_code)?;
            raws.into_iter().map(purchase_from_raw).collect()
        })
    }

    fn pending(&self) -> BackendFuture<'_, Result<Vec<Purchase>, PurchasesError>> {
        Box::pin(async move {
            let host = HOST
                .get()
                .ok_or_else(|| PurchasesError::new(ErrorKind::NotAvailable))?;
            let raws = (host.unfinished)(()).await.map_err(map_billing_code)?;
            raws.into_iter().map(purchase_from_raw).collect()
        })
    }

    fn entitlements(&self) -> BackendFuture<'_, Result<Vec<Entitlement>, PurchasesError>> {
        Box::pin(async move {
            let host = HOST
                .get()
                .ok_or_else(|| PurchasesError::new(ErrorKind::NotAvailable))?;
            let raws = (host.entitlements)(()).await.map_err(map_billing_code)?;
            raws.into_iter().map(entitlement_from_raw).collect()
        })
    }

    fn country_code(&self) -> BackendFuture<'_, Result<String, PurchasesError>> {
        Box::pin(async move {
            let host = HOST
                .get()
                .ok_or_else(|| PurchasesError::new(ErrorKind::NotAvailable))?;
            let code = (host.country_code)(()).await.map_err(map_billing_code)?;
            if code.is_empty() {
                return Err(malformed());
            }
            Ok(code)
        })
    }

    fn cancel(&self) {
        if let Some(host) = HOST.get() {
            (host.cancel)();
        }
    }
}
