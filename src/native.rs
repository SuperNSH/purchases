use std::time::Duration;

use nsh_core::prelude::*;

use crate::{
    error::{ErrorKind, PurchasesError},
    model::{Entitlement, Product, ProductKind, Purchase, PurchaseState},
    options::PurchaseOptions,
    purchases::Purchases,
};

#[derive(JsObject, Clone, Debug, Default)]
pub struct NativePurchaseOptions {
    pub quantity: Option<u32>,
    pub application_username: Option<String>,
    pub timeout_ms: Option<u64>,
}

#[derive(JsObject, Clone, Debug)]
pub struct NativeProduct {
    pub id: String,
    pub title: String,
    pub description: String,
    pub price: String,
    #[prop(skip_none)]
    pub currency_code: Option<String>,
    pub kind: String,
}

#[derive(JsObject, Clone, Debug)]
pub struct NativePurchase {
    pub id: String,
    pub product_id: String,
    pub state: String,
    pub receipt: String,
    #[prop(skip_none)]
    pub purchased_at_ms: Option<u64>,
}

#[derive(JsObject, Clone, Debug)]
pub struct NativeEntitlement {
    pub product_id: String,
    pub active: bool,
    #[prop(skip_none)]
    pub expires_at_ms: Option<u64>,
}

#[class]
pub struct NativePurchases {
    purchases: Purchases,
}

#[class]
impl NativePurchases {
    pub fn new() -> NativePurchases {
        NativePurchases {
            purchases: Purchases::new(),
        }
    }

    pub async fn is_available(this: Instance<Self>) -> Result<bool, JsError> {
        let purchases = this.with(|native| native.purchases.clone());
        purchases.is_available().await.map_err(into_js)
    }

    pub async fn initialize(this: Instance<Self>) -> Result<(), JsError> {
        let purchases = this.with(|native| native.purchases.clone());
        purchases.initialize().await.map_err(into_js)
    }

    pub async fn products(
        this: Instance<Self>,
        ids: Vec<String>,
    ) -> Result<Vec<NativeProduct>, JsError> {
        let purchases = this.with(|native| native.purchases.clone());
        let products = purchases.products(&ids).await.map_err(into_js)?;
        Ok(products.into_iter().map(native_product).collect())
    }

    pub async fn purchase(
        this: Instance<Self>,
        product_id: String,
        options: Option<NativePurchaseOptions>,
    ) -> Result<NativePurchase, JsError> {
        let purchases = this.with(|native| native.purchases.clone());
        let options = to_purchase_options(options.unwrap_or_default());
        let purchase = purchases
            .purchase(&product_id, options)
            .await
            .map_err(into_js)?;
        Ok(native_purchase(purchase))
    }

    pub async fn finish(this: Instance<Self>, purchase: NativePurchase) -> Result<(), JsError> {
        let purchases = this.with(|native| native.purchases.clone());
        let purchase = model_purchase(purchase)?;
        purchases.finish(&purchase).await.map_err(into_js)
    }

    pub async fn consume(this: Instance<Self>, purchase: NativePurchase) -> Result<(), JsError> {
        let purchases = this.with(|native| native.purchases.clone());
        let purchase = model_purchase(purchase)?;
        purchases.consume(&purchase).await.map_err(into_js)
    }

    pub async fn restore(this: Instance<Self>) -> Result<Vec<NativePurchase>, JsError> {
        let purchases = this.with(|native| native.purchases.clone());
        let restored = purchases.restore().await.map_err(into_js)?;
        Ok(restored.into_iter().map(native_purchase).collect())
    }

    pub async fn pending(this: Instance<Self>) -> Result<Vec<NativePurchase>, JsError> {
        let purchases = this.with(|native| native.purchases.clone());
        let pending = purchases.pending().await.map_err(into_js)?;
        Ok(pending.into_iter().map(native_purchase).collect())
    }

    pub async fn entitlements(this: Instance<Self>) -> Result<Vec<NativeEntitlement>, JsError> {
        let purchases = this.with(|native| native.purchases.clone());
        let entitlements = purchases.entitlements().await.map_err(into_js)?;
        Ok(entitlements.into_iter().map(native_entitlement).collect())
    }

    pub async fn country_code(this: Instance<Self>) -> Result<String, JsError> {
        let purchases = this.with(|native| native.purchases.clone());
        purchases.country_code().await.map_err(into_js)
    }

    pub async fn cancel(this: Instance<Self>) -> Result<bool, JsError> {
        let purchases = this.with(|native| native.purchases.clone());
        purchases.cancel().await.map_err(into_js)
    }
}

impl Default for NativePurchases {
    fn default() -> Self {
        Self::new()
    }
}

fn into_js(error: PurchasesError) -> JsError {
    JsError::Error(error.kind().message().to_owned()).with_code(error.code())
}

fn invalid(message: &str) -> JsError {
    JsError::Error(message.to_owned()).with_code(ErrorKind::InvalidArgument.code())
}

fn kind_name(kind: ProductKind) -> String {
    match kind {
        ProductKind::Consumable => "consumable",
        ProductKind::NonConsumable => "nonConsumable",
        ProductKind::Subscription => "subscription",
        ProductKind::OneTime => "oneTime",
    }
    .to_owned()
}

fn state_name(state: PurchaseState) -> String {
    match state {
        PurchaseState::Pending => "pending",
        PurchaseState::Purchased => "purchased",
        PurchaseState::Restored => "restored",
    }
    .to_owned()
}

fn native_product(product: Product) -> NativeProduct {
    NativeProduct {
        id: product.id,
        title: product.title,
        description: product.description,
        price: product.price,
        currency_code: product.currency_code,
        kind: kind_name(product.kind),
    }
}

fn native_purchase(purchase: Purchase) -> NativePurchase {
    NativePurchase {
        id: purchase.id,
        product_id: purchase.product_id,
        state: state_name(purchase.state),
        receipt: purchase.receipt,
        purchased_at_ms: purchase.purchased_at_ms,
    }
}

fn native_entitlement(entitlement: Entitlement) -> NativeEntitlement {
    NativeEntitlement {
        product_id: entitlement.product_id,
        active: entitlement.active,
        expires_at_ms: entitlement.expires_at_ms,
    }
}

fn model_purchase(purchase: NativePurchase) -> Result<Purchase, JsError> {
    let state = match purchase.state.as_str() {
        "pending" => PurchaseState::Pending,
        "purchased" => PurchaseState::Purchased,
        "restored" => PurchaseState::Restored,
        _ => {
            return Err(invalid(
                "state must be \"pending\", \"purchased\" or \"restored\"",
            ));
        }
    };
    Ok(Purchase {
        id: purchase.id,
        product_id: purchase.product_id,
        state,
        receipt: purchase.receipt,
        purchased_at_ms: purchase.purchased_at_ms,
    })
}

fn to_purchase_options(options: NativePurchaseOptions) -> PurchaseOptions {
    PurchaseOptions {
        quantity: options.quantity.unwrap_or(1),
        application_username: options.application_username,
        timeout: options.timeout_ms.map(Duration::from_millis),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_has_the_name_tsx_uses() {
        assert_eq!(kind_name(ProductKind::Consumable), "consumable");
        assert_eq!(kind_name(ProductKind::NonConsumable), "nonConsumable");
        assert_eq!(kind_name(ProductKind::Subscription), "subscription");
        assert_eq!(kind_name(ProductKind::OneTime), "oneTime");
    }

    #[test]
    fn each_state_has_the_name_tsx_uses() {
        assert_eq!(state_name(PurchaseState::Pending), "pending");
        assert_eq!(state_name(PurchaseState::Purchased), "purchased");
        assert_eq!(state_name(PurchaseState::Restored), "restored");
    }

    fn tsx_purchase(state: &str) -> NativePurchase {
        NativePurchase {
            id: "fake-pro_unlock-1".to_owned(),
            product_id: "pro_unlock".to_owned(),
            state: state.to_owned(),
            receipt: "sandbox-receipt-pro_unlock".to_owned(),
            purchased_at_ms: None,
        }
    }

    #[test]
    fn an_unknown_state_is_refused_and_a_known_one_is_kept() {
        assert!(model_purchase(tsx_purchase("held")).is_err());

        let purchase = model_purchase(tsx_purchase("purchased")).ok();
        assert_eq!(
            purchase.map(|purchase| purchase.state),
            Some(PurchaseState::Purchased)
        );
    }

    #[test]
    fn unset_options_keep_the_defaults() {
        let options = to_purchase_options(NativePurchaseOptions::default());
        assert_eq!(options, PurchaseOptions::default());
    }
}
