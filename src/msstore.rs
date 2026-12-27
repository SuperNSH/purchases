use crate::{
    error::{ErrorKind, PurchasesError},
    model::ProductKind,
};

pub(crate) const PURCHASE_SUCCEEDED: i32 = 0;
pub(crate) const PURCHASE_ALREADY_PURCHASED: i32 = 1;
pub(crate) const PURCHASE_NOT_PURCHASED: i32 = 2;
pub(crate) const PURCHASE_NETWORK_ERROR: i32 = 3;

pub(crate) const FULFILLMENT_SUCCEEDED: i32 = 0;
pub(crate) const FULFILLMENT_INSUFFICIENT_QUANTITY: i32 = 1;
pub(crate) const FULFILLMENT_NETWORK_ERROR: i32 = 2;

const APP_UNKNOWN_TO_STORE: i32 = 0x803F_6107_u32 as i32;
const NO_SUCH_USER: i32 = 0x8007_0525_u32 as i32;
const NAME_NOT_RESOLVED: i32 = 0x8007_2EE7_u32 as i32;
const CANNOT_CONNECT: i32 = 0x8007_2EFD_u32 as i32;
const INTERNET_TIMEOUT: i32 = 0x8007_2EE2_u32 as i32;
const CONNECTION_ABORTED: i32 = 0x8007_2EFE_u32 as i32;

const UNIX_EPOCH_TICKS: i64 = 116_444_736_000_000_000;
const TICKS_PER_MS: i64 = 10_000;
const NEVER_EXPIRES_MS: u64 = 253_370_764_800_000;

pub(crate) fn hresult(code: i32) -> PurchasesError {
    let kind = match code {
        APP_UNKNOWN_TO_STORE => ErrorKind::NotAvailable,
        NO_SUCH_USER => ErrorKind::NotAllowed,
        NAME_NOT_RESOLVED | CANNOT_CONNECT | INTERNET_TIMEOUT | CONNECTION_ABORTED => {
            ErrorKind::Network
        }
        _ => ErrorKind::Backend,
    };
    PurchasesError::new(kind).with_status(i64::from(code))
}

pub(crate) fn purchase_outcome(status: i32, extended: i32) -> Result<(), PurchasesError> {
    match status {
        PURCHASE_SUCCEEDED => Ok(()),
        PURCHASE_ALREADY_PURCHASED => Err(PurchasesError::new(ErrorKind::AlreadyOwned)),
        PURCHASE_NOT_PURCHASED if extended >= 0 => Err(PurchasesError::new(ErrorKind::Cancelled)),
        PURCHASE_NETWORK_ERROR => {
            Err(PurchasesError::new(ErrorKind::Network).with_status(i64::from(extended)))
        }
        _ => Err(hresult(extended)),
    }
}

pub(crate) fn fulfillment_outcome(status: i32, extended: i32) -> Result<(), PurchasesError> {
    match status {
        FULFILLMENT_SUCCEEDED => Ok(()),
        FULFILLMENT_INSUFFICIENT_QUANTITY => Err(PurchasesError::new(ErrorKind::NotOwned)),
        FULFILLMENT_NETWORK_ERROR => {
            Err(PurchasesError::new(ErrorKind::Network).with_status(i64::from(extended)))
        }
        _ => Err(hresult(extended)),
    }
}

pub(crate) fn product_kind(store_kind: &str, subscription: bool) -> Option<ProductKind> {
    match store_kind {
        "Consumable" | "UnmanagedConsumable" => Some(ProductKind::Consumable),
        "Durable" if subscription => Some(ProductKind::Subscription),
        "Durable" => Some(ProductKind::NonConsumable),
        _ => None,
    }
}

pub(crate) fn unix_ms(universal_time: i64) -> Option<u64> {
    let ticks = universal_time.checked_sub(UNIX_EPOCH_TICKS)?;
    u64::try_from(ticks / TICKS_PER_MS)
        .ok()
        .filter(|ms| *ms > 0)
}

pub(crate) fn expiry_ms(universal_time: i64) -> Option<u64> {
    unix_ms(universal_time).filter(|ms| *ms < NEVER_EXPIRES_MS)
}

pub(crate) fn license_product_id(token: &str, sku_store_id: &str) -> String {
    if token.is_empty() {
        let store_id = sku_store_id.split('/').next();
        store_id.unwrap_or(sku_store_id).to_owned()
    } else {
        token.to_owned()
    }
}

pub(crate) fn consumable_id(store_id: &str, acquired_ms: Option<u64>) -> String {
    match acquired_ms {
        Some(ms) => format!("{store_id}:{ms}"),
        None => store_id.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(answer: Result<(), PurchasesError>) -> Option<ErrorKind> {
        answer.err().map(|error| error.kind())
    }

    #[test]
    fn each_purchase_status_has_its_code() {
        assert_eq!(kind(purchase_outcome(0, 0)), None);
        assert_eq!(kind(purchase_outcome(1, 0)), Some(ErrorKind::AlreadyOwned));
        assert_eq!(kind(purchase_outcome(2, 0)), Some(ErrorKind::Cancelled));
        assert_eq!(kind(purchase_outcome(3, 0)), Some(ErrorKind::Network));
        assert_eq!(kind(purchase_outcome(4, -1)), Some(ErrorKind::Backend));
        assert_eq!(
            kind(purchase_outcome(2, APP_UNKNOWN_TO_STORE)),
            Some(ErrorKind::NotAvailable)
        );
    }

    #[test]
    fn each_fulfillment_status_has_its_code() {
        assert_eq!(kind(fulfillment_outcome(0, 0)), None);
        assert_eq!(kind(fulfillment_outcome(1, 0)), Some(ErrorKind::NotOwned));
        assert_eq!(kind(fulfillment_outcome(2, 0)), Some(ErrorKind::Network));
        assert_eq!(kind(fulfillment_outcome(3, -1)), Some(ErrorKind::Backend));
    }

    #[test]
    fn an_hresult_keeps_its_raw_value() {
        let error = hresult(NO_SUCH_USER);
        assert_eq!(error.kind(), ErrorKind::NotAllowed);
        assert_eq!(error.status(), Some(i64::from(NO_SUCH_USER)));
        assert_eq!(hresult(CANNOT_CONNECT).kind(), ErrorKind::Network);
        assert_eq!(hresult(-1).kind(), ErrorKind::Backend);
    }

    #[test]
    fn store_product_kinds_map_to_ours() {
        assert_eq!(
            product_kind("Consumable", false),
            Some(ProductKind::Consumable)
        );
        assert_eq!(
            product_kind("UnmanagedConsumable", false),
            Some(ProductKind::Consumable)
        );
        assert_eq!(
            product_kind("Durable", false),
            Some(ProductKind::NonConsumable)
        );
        assert_eq!(
            product_kind("Durable", true),
            Some(ProductKind::Subscription)
        );
        assert_eq!(product_kind("Game", false), None);
    }

    #[test]
    fn windows_times_become_unix_milliseconds() {
        assert_eq!(
            unix_ms(UNIX_EPOCH_TICKS + 1_000 * TICKS_PER_MS),
            Some(1_000)
        );
        assert_eq!(unix_ms(0), None);
        assert_eq!(expiry_ms(i64::MAX), None);
        assert_eq!(expiry_ms(UNIX_EPOCH_TICKS + TICKS_PER_MS), Some(1));
    }

    #[test]
    fn ids_come_from_the_offer_token_or_the_store_id() {
        assert_eq!(license_product_id("pro_unlock", "9NABC/0010"), "pro_unlock");
        assert_eq!(license_product_id("", "9NABC/0010"), "9NABC");
        assert_eq!(consumable_id("9NABC", Some(5)), "9NABC:5");
        assert_eq!(consumable_id("9NABC", None), "9NABC");
    }
}
