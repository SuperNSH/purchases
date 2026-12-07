use std::sync::{Arc, OnceLock};

use nsh_core::prelude::*;
use nsh_engine::{Clock, EngineConfig, Root};
use nsh_purchases::{FakeBackend, Purchases};
use nsh_testing::Headless;

static FAKE: OnceLock<FakeBackend> = OnceLock::new();

fn fake() -> FakeBackend {
    FAKE.get_or_init(FakeBackend::new).clone()
}

#[component]
pub fn TestApp() -> impl IntoElement {
    rust_app::screen(Purchases::with_backend(Arc::new(fake())))
}

#[test]
fn products_load_and_a_purchase_finishes_with_the_fake_store() -> Result<(), String> {
    let backend = fake();
    let config = EngineConfig {
        clock: Clock::manual(std::time::SystemTime::UNIX_EPOCH),
        ..EngineConfig::new(Root::of::<TestApp>())
    };
    let mut app = Headless::start(config).map_err(|e| format!("the engine did not start: {e}"))?;
    app.wait_for("idle")?;

    app.press("id:load").map_err(|e| e.to_string())?;
    app.wait_for("products pro_unlock,coins_100,pro_monthly")?;
    assert_eq!(backend.product_queries(), 1);

    app.press("id:buy").map_err(|e| e.to_string())?;
    app.wait_for("waiting for the store")?;
    let purchase = backend
        .prepared_purchase()
        .ok_or("the fake store had no purchase waiting")?;
    assert!(backend.finish_purchase(Ok(purchase)));
    app.wait_for("bought pro_unlock")?;
    assert_eq!(backend.purchases_started(), 1);

    app.press("id:finish").map_err(|e| e.to_string())?;
    app.wait_for("finished pro_unlock")?;
    app.wait_for("rights pro_unlock")?;
    assert_eq!(backend.finishes(), 1);
    Ok(())
}
