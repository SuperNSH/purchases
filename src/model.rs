#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProductKind {
    Consumable,
    NonConsumable,
    Subscription,
    OneTime,
}

#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PurchaseState {
    Pending,
    Purchased,
    Restored,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Product {
    pub id: String,
    pub title: String,
    pub description: String,
    pub price: String,
    pub currency_code: Option<String>,
    pub kind: ProductKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Purchase {
    pub id: String,
    pub product_id: String,
    pub state: PurchaseState,
    pub receipt: String,
    pub purchased_at_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entitlement {
    pub product_id: String,
    pub active: bool,
    pub expires_at_ms: Option<u64>,
}
