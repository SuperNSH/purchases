use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use nsh_base::theme;
use nsh_core::element::desktop::window;
use nsh_core::prelude::*;
use nsh_purchases::{FakeBackend, Purchase, PurchaseOptions, Purchases};

#[native_module("rust-app/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

#[component]
pub fn App() -> impl IntoElement {
    window().id("main").content(|| screen(demo_purchases()))
}

fn demo_purchases() -> Purchases {
    static PURCHASES: OnceLock<Purchases> = OnceLock::new();
    PURCHASES
        .get_or_init(|| Purchases::with_backend(Arc::new(FakeBackend::new())))
        .clone()
}

pub fn screen(purchases: Purchases) -> impl IntoElement {
    let owner = Owner::current();
    let status = signal("idle".to_owned());
    let products = signal(String::new());
    let rights = signal("none".to_owned());
    let bought: Arc<Mutex<Option<Purchase>>> = Arc::new(Mutex::new(None));
    let inflight = stored(None::<Spawned<()>>);

    let on_load = {
        let purchases = purchases.clone();
        move || {
            let purchases = purchases.clone();
            status.set("loading".to_owned());
            let task = owner.run(|| {
                spawn(async move {
                    if let Err(error) = purchases.initialize().await {
                        status.set(error.code().to_owned());
                        return;
                    }
                    let ids = vec![
                        "pro_unlock".to_owned(),
                        "coins_100".to_owned(),
                        "pro_monthly".to_owned(),
                    ];
                    match purchases.products(&ids).await {
                        Ok(found) => {
                            let listed: Vec<String> = found.into_iter().map(|p| p.id).collect();
                            products.set(listed.join(","));
                            status.set("loaded".to_owned());
                        }
                        Err(error) => status.set(error.code().to_owned()),
                    }
                })
            });
            drop(inflight.replace(Some(task)));
        }
    };

    let on_buy = {
        let purchases = purchases.clone();
        let bought = Arc::clone(&bought);
        move || {
            let purchases = purchases.clone();
            let bought = Arc::clone(&bought);
            status.set("waiting for the store".to_owned());
            let task = owner.run(|| {
                spawn(async move {
                    match purchases
                        .purchase("pro_unlock", PurchaseOptions::default())
                        .await
                    {
                        Ok(purchase) => {
                            *bought.lock().unwrap_or_else(PoisonError::into_inner) = Some(purchase);
                            status.set("bought pro_unlock".to_owned());
                        }
                        Err(error) => status.set(error.code().to_owned()),
                    }
                })
            });
            drop(inflight.replace(Some(task)));
        }
    };

    let on_finish = {
        let purchases = purchases.clone();
        let bought = Arc::clone(&bought);
        move || {
            let purchase = bought.lock().unwrap_or_else(PoisonError::into_inner).take();
            let Some(purchase) = purchase else {
                status.set("nothing bought".to_owned());
                return;
            };
            let purchases = purchases.clone();
            status.set("finishing".to_owned());
            let task = owner.run(|| {
                spawn(async move {
                    if let Err(error) = purchases.finish(&purchase).await {
                        status.set(error.code().to_owned());
                        return;
                    }
                    status.set("finished pro_unlock".to_owned());
                    match purchases.entitlements().await {
                        Ok(held) => {
                            let ids: Vec<String> = held.into_iter().map(|e| e.product_id).collect();
                            rights.set(ids.join(","));
                        }
                        Err(error) => status.set(error.code().to_owned()),
                    }
                })
            });
            drop(inflight.replace(Some(task)));
        }
    };

    view()
        .flex_1()
        .items_center()
        .justify_center()
        .gap_4()
        .bg(move || theme().background)
        .text_color(move || theme().foreground)
        .child(text("nsh-purchases"))
        .child(text(move || status.get()))
        .child(text(move || format!("products {}", products.get())))
        .child(text(move || format!("rights {}", rights.get())))
        .child(
            view()
                .test_id("load")
                .role(AccessibilityRole::Button)
                .label("Load products")
                .on_press(on_load)
                .child(text("Load products")),
        )
        .child(
            view()
                .test_id("buy")
                .role(AccessibilityRole::Button)
                .label("Buy Pro")
                .on_press(on_buy)
                .child(text("Buy Pro")),
        )
        .child(
            view()
                .test_id("finish")
                .role(AccessibilityRole::Button)
                .label("Finish")
                .on_press(on_finish)
                .child(text("Finish")),
        )
}
