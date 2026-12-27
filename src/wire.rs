use serde_json::Value;

#[cfg(any(test, target_os = "android"))]
use crate::android::{BillingEntitlement, BillingProduct, BillingPurchase};
#[cfg(any(test, nsh_storekit))]
use crate::apple::{StoreKitEntitlement, StoreKitProduct, StoreKitPurchase};

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Refused {
    pub(crate) code: i64,
    pub(crate) message: String,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Malformed;

pub(crate) fn reply(text: &str) -> Result<Result<Value, Refused>, Malformed> {
    let mut reply: Value = serde_json::from_str(text).map_err(|_| Malformed)?;
    if let Some(code) = reply.get("code").and_then(Value::as_i64) {
        let message = reply.get("message").and_then(Value::as_str);
        return Ok(Err(Refused {
            code,
            message: message.unwrap_or_default().to_owned(),
        }));
    }
    reply.get_mut("ok").map(|ok| Ok(ok.take())).ok_or(Malformed)
}

fn text(value: &Value, key: &str) -> Result<String, Malformed> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or(Malformed)
}

fn number(value: &Value, key: &str) -> Result<i64, Malformed> {
    value.get(key).and_then(Value::as_i64).ok_or(Malformed)
}

fn optional_text(value: &Value, key: &str) -> Option<String> {
    let found = value.get(key).and_then(Value::as_str);
    found.filter(|text| !text.is_empty()).map(str::to_owned)
}

fn optional_millis(value: &Value, key: &str) -> Option<u64> {
    value.get(key).and_then(Value::as_u64)
}

pub(crate) fn list<T>(
    value: &Value,
    item: fn(&Value) -> Result<T, Malformed>,
) -> Result<Vec<T>, Malformed> {
    value
        .as_array()
        .ok_or(Malformed)?
        .iter()
        .map(item)
        .collect()
}

pub(crate) fn string(value: &Value) -> Result<String, Malformed> {
    value.as_str().map(str::to_owned).ok_or(Malformed)
}

#[cfg(any(test, nsh_storekit))]
pub(crate) fn storekit_product(value: &Value) -> Result<StoreKitProduct, Malformed> {
    Ok(StoreKitProduct {
        id: text(value, "id")?,
        title: text(value, "title")?,
        description: text(value, "description")?,
        display_price: text(value, "price")?,
        currency_code: optional_text(value, "currency"),
        kind: number(value, "kind")?,
    })
}

#[cfg(any(test, nsh_storekit))]
pub(crate) fn storekit_purchase(value: &Value) -> Result<StoreKitPurchase, Malformed> {
    Ok(StoreKitPurchase {
        transaction_id: text(value, "id")?,
        product_id: text(value, "productId")?,
        state: number(value, "state")?,
        json_receipt: text(value, "receipt")?,
        purchased_at_ms: optional_millis(value, "purchasedAtMs"),
    })
}

#[cfg(any(test, nsh_storekit))]
pub(crate) fn storekit_entitlement(value: &Value) -> Result<StoreKitEntitlement, Malformed> {
    Ok(StoreKitEntitlement {
        product_id: text(value, "productId")?,
        active: true,
        expires_at_ms: optional_millis(value, "expiresAtMs"),
    })
}

#[cfg(any(test, target_os = "android"))]
pub(crate) fn billing_product(value: &Value) -> Result<BillingProduct, Malformed> {
    Ok(BillingProduct {
        id: text(value, "id")?,
        title: text(value, "title")?,
        description: text(value, "description")?,
        display_price: text(value, "price")?,
        currency_code: optional_text(value, "currency"),
        kind: number(value, "kind")?,
    })
}

#[cfg(any(test, target_os = "android"))]
pub(crate) fn billing_purchase(value: &Value) -> Result<BillingPurchase, Malformed> {
    Ok(BillingPurchase {
        purchase_token: text(value, "id")?,
        product_id: text(value, "productId")?,
        state: number(value, "state")?,
        kind: number(value, "kind")?,
        receipt: text(value, "receipt")?,
        purchased_at_ms: optional_millis(value, "purchasedAtMs"),
    })
}

#[cfg(any(test, target_os = "android"))]
pub(crate) fn billing_entitlement(value: &Value) -> Result<BillingEntitlement, Malformed> {
    Ok(BillingEntitlement {
        product_id: text(value, "productId")?,
        active: true,
        expires_at_ms: optional_millis(value, "expiresAtMs"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(text: &str) -> Value {
        reply(text).unwrap().unwrap()
    }

    #[test]
    fn a_reply_is_a_value_a_refusal_or_malformed() {
        assert_eq!(ok(r#"{"ok":"US"}"#), Value::from("US"));
        assert_eq!(
            reply(r#"{"code":2,"message":"stopped"}"#),
            Ok(Err(Refused {
                code: 2,
                message: "stopped".to_owned()
            }))
        );
        assert_eq!(reply("{}"), Err(Malformed));
        assert_eq!(reply("not json"), Err(Malformed));
    }

    #[test]
    fn storekit_replies_keep_every_field() {
        let products = ok(
            r#"{"ok":[{"id":"a","title":"A","description":"d","price":"$1","currency":"USD","kind":0}]}"#,
        );
        assert_eq!(
            list(&products, storekit_product).unwrap(),
            [StoreKitProduct {
                id: "a".to_owned(),
                title: "A".to_owned(),
                description: "d".to_owned(),
                display_price: "$1".to_owned(),
                currency_code: Some("USD".to_owned()),
                kind: 0,
            }]
        );
        let purchase = ok(
            r#"{"ok":{"id":"7","productId":"a","state":1,"receipt":"jws","purchasedAtMs":1700000000000}}"#,
        );
        assert_eq!(
            storekit_purchase(&purchase).unwrap(),
            StoreKitPurchase {
                transaction_id: "7".to_owned(),
                product_id: "a".to_owned(),
                state: 1,
                json_receipt: "jws".to_owned(),
                purchased_at_ms: Some(1_700_000_000_000),
            }
        );
        let held = ok(r#"{"ok":[{"productId":"a","expiresAtMs":5},{"productId":"b"}]}"#);
        let held = list(&held, storekit_entitlement).unwrap();
        assert_eq!(held[0].expires_at_ms, Some(5));
        assert_eq!(held[1].expires_at_ms, None);
    }

    #[test]
    fn billing_replies_keep_every_field() {
        let products = ok(
            r#"{"ok":[{"id":"a","title":"A","description":"","price":"$1","currency":"","kind":3}]}"#,
        );
        let products = list(&products, billing_product).unwrap();
        assert_eq!(products[0].kind, 3);
        assert_eq!(products[0].currency_code, None);
        let purchase = ok(
            r#"{"ok":{"id":"token","productId":"a","state":2,"kind":2,"receipt":"{}","purchasedAtMs":9}}"#,
        );
        let purchase = billing_purchase(&purchase).unwrap();
        assert_eq!(purchase.purchase_token, "token");
        assert_eq!((purchase.state, purchase.kind), (2, 2));
        assert_eq!(purchase.purchased_at_ms, Some(9));
        let held = ok(r#"{"ok":[{"productId":"a"}]}"#);
        assert!(list(&held, billing_entitlement).unwrap()[0].active);
    }

    #[test]
    fn a_reply_with_a_missing_field_is_malformed() {
        let value = ok(r#"{"ok":{"id":"7"}}"#);
        assert!(storekit_purchase(&value).is_err());
        assert!(billing_purchase(&value).is_err());
        assert!(list(&value, storekit_product).is_err());
        assert!(string(&value).is_err());
    }
}
