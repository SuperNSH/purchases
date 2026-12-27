use std::{
    ffi::{CStr, CString, c_char},
    sync::{Arc, OnceLock},
};

use serde_json::{Value, json};

use crate::{
    apple::{PurchaseRequest, StoreKitCode, StoreKitHost},
    calls,
    wire::{self, Malformed},
};

unsafe extern "C" {
    fn nsh_purchases_call(
        id: u64,
        operation: *const c_char,
        arguments: *const c_char,
        reply: extern "C" fn(u64, *const c_char),
    );
}

extern "C" fn replied(id: u64, text: *const c_char) {
    if text.is_null() {
        return;
    }
    // SAFETY: the Swift bridge passes a NUL-terminated string that lives for this call.
    let text = unsafe { CStr::from_ptr(text) };
    calls::reply(id, text.to_string_lossy().into_owned());
}

fn unknown(message: &str) -> StoreKitCode {
    StoreKitCode {
        raw: 0,
        message: message.to_owned(),
    }
}

async fn ask<T>(
    operation: &'static str,
    arguments: Value,
    read: impl FnOnce(&Value) -> Result<T, Malformed>,
) -> Result<T, StoreKitCode> {
    let call = calls::begin();
    let operation = CString::new(operation).map_err(|_| unknown("bad operation"))?;
    let arguments = CString::new(arguments.to_string()).map_err(|_| unknown("bad arguments"))?;
    // SAFETY: both strings are NUL-terminated and the bridge copies them before returning.
    unsafe { nsh_purchases_call(call.id, operation.as_ptr(), arguments.as_ptr(), replied) };
    let text = call.replied().await.ok_or_else(|| unknown("no reply"))?;
    let value = wire::reply(&text)
        .map_err(|_| unknown("unreadable reply"))?
        .map_err(|refused| StoreKitCode {
            raw: refused.code,
            message: refused.message,
        })?;
    read(&value).map_err(|_| unknown("unreadable reply"))
}

fn done(_: &Value) -> Result<(), Malformed> {
    Ok(())
}

pub(crate) fn host() -> Arc<StoreKitHost> {
    static HOST: OnceLock<Arc<StoreKitHost>> = OnceLock::new();
    Arc::clone(HOST.get_or_init(|| {
        Arc::new(StoreKitHost {
            products: Arc::new(|ids: Vec<String>| {
                Box::pin(ask("products", json!({ "ids": ids }), |value| {
                    wire::list(value, wire::storekit_product)
                }))
            }),
            purchase: Arc::new(|request: PurchaseRequest| {
                let arguments = json!({
                    "productId": request.product_id,
                    "quantity": request.quantity,
                    "account": request.application_username,
                });
                Box::pin(ask("purchase", arguments, wire::storekit_purchase))
            }),
            finish: Arc::new(|id: String| Box::pin(ask("finish", json!({ "id": id }), done))),
            restore: Arc::new(|| {
                Box::pin(ask("restore", json!({}), |value| {
                    wire::list(value, wire::storekit_purchase)
                }))
            }),
            unfinished: Arc::new(|| {
                Box::pin(ask("unfinished", json!({}), |value| {
                    wire::list(value, wire::storekit_purchase)
                }))
            }),
            entitlements: Arc::new(|| {
                Box::pin(ask("entitlements", json!({}), |value| {
                    wire::list(value, wire::storekit_entitlement)
                }))
            }),
            storefront: Arc::new(|| Box::pin(ask("storefront", json!({}), wire::string))),
            cancel: || {},
        })
    }))
}
