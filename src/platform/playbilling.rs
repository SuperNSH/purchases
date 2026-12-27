use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, OnceLock},
};

use nsh::jni::{
    JNIEnv,
    objects::{JClass, JObject, JString, JValue},
    sys::{jlong, jobject},
};
use nsh_core::element::run_on_main_thread;
use serde_json::{Value, json};

use crate::{
    android::{self, BillingCode, BillingHost, BillingPurchase, PurchaseRequest},
    calls::{self, Call},
    wire::{self, Malformed},
};

const BRIDGE_CLASS: &str = "dev.supernsh.purchases.PurchasesBridge";
const BRIDGE_CALL: &str = "(Landroid/content/Context;Landroid/app/Activity;\
                           JLjava/lang/String;Ljava/lang/String;)V";

fn refusal(raw: i64, message: &str) -> BillingCode {
    BillingCode {
        raw,
        message: message.to_owned(),
    }
}

fn missing_bridge() -> BillingCode {
    refusal(
        android::BILLING_UNAVAILABLE,
        "the Play Billing Library is not in this app",
    )
}

fn no_activity() -> BillingCode {
    refusal(android::BILLING_UNAVAILABLE, "no activity is in front")
}

fn application() -> Option<JObject<'static>> {
    let android = catch_unwind(ndk_context::android_context).ok()?;
    let context: jobject = android.context().cast();
    // SAFETY: ndk-context holds a global reference to the application for the life of the process.
    (!context.is_null()).then(|| unsafe { JObject::from_raw(context) })
}

fn load<'local>(
    env: &mut JNIEnv<'local>,
    context: &JObject<'_>,
) -> nsh::jni::errors::Result<JClass<'local>> {
    let name = env.new_string(BRIDGE_CLASS)?;
    let loader = env
        .call_method(context, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
        .l()?;
    let class = env
        .call_method(
            &loader,
            "loadClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            &[JValue::Object(&name)],
        )?
        .l()?;
    Ok(JClass::from(class))
}

pub(crate) fn available() -> bool {
    let Some(context) = application() else {
        return false;
    };
    nsh::with_env(|env| load(env, &context).map(drop)).is_ok()
}

fn invoke(
    env: &mut JNIEnv<'_>,
    activity: &JObject<'_>,
    id: u64,
    operation: &str,
    arguments: &str,
) -> nsh::jni::errors::Result<()> {
    let Some(context) = application() else {
        return Err(nsh::jni::errors::Error::NullPtr("no application context"));
    };
    let class = load(env, &context)?;
    let operation = env.new_string(operation)?;
    let arguments = env.new_string(arguments)?;
    env.call_static_method(
        &class,
        "call",
        BRIDGE_CALL,
        &[
            JValue::Object(&context),
            JValue::Object(activity),
            JValue::Long(id as jlong),
            JValue::Object(&operation),
            JValue::Object(&arguments),
        ],
    )?;
    Ok(())
}

fn send(id: u64, operation: &str, arguments: &str) -> Result<(), BillingCode> {
    nsh::with_env(|env| invoke(env, &JObject::null(), id, operation, arguments))
        .map_err(|_| missing_bridge())
}

fn send_from_front(id: u64, arguments: &str) -> Result<(), BillingCode> {
    let sent = nsh::with_env(|env| {
        let Some(activity) = nsh::presenting_activity(env)? else {
            return Ok(false);
        };
        invoke(env, activity.as_obj(), id, "purchase", arguments)?;
        Ok(true)
    })
    .map_err(|_| missing_bridge())?;
    if sent { Ok(()) } else { Err(no_activity()) }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_supernsh_purchases_PurchasesBridge_onReply(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jlong,
    text: JString<'_>,
) {
    if let Ok(text) = env.get_string(&text) {
        calls::reply(id as u64, text.into());
    }
}

async fn read_reply<T>(
    waiting: Call,
    read: impl FnOnce(&Value) -> Result<T, Malformed>,
) -> Result<T, BillingCode> {
    let unreadable = || refusal(android::ERROR, "unreadable reply");
    let text = waiting.replied().await.ok_or_else(unreadable)?;
    let value = wire::reply(&text)
        .map_err(|_| unreadable())?
        .map_err(|refused| BillingCode {
            raw: refused.code,
            message: refused.message,
        })?;
    read(&value).map_err(|_| unreadable())
}

async fn ask<T>(
    operation: &'static str,
    arguments: Value,
    read: impl FnOnce(&Value) -> Result<T, Malformed>,
) -> Result<T, BillingCode> {
    let waiting = calls::begin();
    send(waiting.id, operation, &arguments.to_string())?;
    read_reply(waiting, read).await
}

async fn buy(request: PurchaseRequest) -> Result<BillingPurchase, BillingCode> {
    let arguments = json!({
        "productId": request.product_id,
        "quantity": request.quantity,
        "account": request.application_username,
    })
    .to_string();
    let waiting = calls::begin();
    let id = waiting.id;
    let shown = catch_unwind(AssertUnwindSafe(move || {
        run_on_main_thread(move || send_from_front(id, &arguments))
    }))
    .map_err(|_| no_activity())?;
    shown.await.map_err(|_| no_activity())??;
    read_reply(waiting, wire::billing_purchase).await
}

fn done(_: &Value) -> Result<(), Malformed> {
    Ok(())
}

fn stop_waiting() {
    let _ = send(0, "cancel", "{}");
}

pub(crate) fn host() -> &'static BillingHost {
    static HOST: OnceLock<BillingHost> = OnceLock::new();
    HOST.get_or_init(|| BillingHost {
        connect: Arc::new(|()| Box::pin(ask("connect", json!({}), done))),
        products: Arc::new(|ids: Vec<String>| {
            Box::pin(ask("products", json!({ "ids": ids }), |value| {
                wire::list(value, wire::billing_product)
            }))
        }),
        purchase: Arc::new(|request: PurchaseRequest| Box::pin(buy(request))),
        acknowledge: Arc::new(|token: String| {
            Box::pin(ask("acknowledge", json!({ "token": token }), done))
        }),
        consume: Arc::new(|token: String| {
            Box::pin(ask("consume", json!({ "token": token }), done))
        }),
        restore: Arc::new(|()| {
            Box::pin(ask("restore", json!({}), |value| {
                wire::list(value, wire::billing_purchase)
            }))
        }),
        unfinished: Arc::new(|()| {
            Box::pin(ask("unfinished", json!({}), |value| {
                wire::list(value, wire::billing_purchase)
            }))
        }),
        entitlements: Arc::new(|()| {
            Box::pin(ask("entitlements", json!({}), |value| {
                wire::list(value, wire::billing_entitlement)
            }))
        }),
        country_code: Arc::new(|()| Box::pin(ask("country", json!({}), wire::string))),
        cancel: stop_waiting,
    })
}
