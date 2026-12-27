#![cfg(target_os = "macos")]

use std::{future::Future, time::Duration};

use nsh_purchases::{ErrorKind, Purchase, PurchaseState, Purchases};

fn run<F: Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap()
        .block_on(async {
            tokio::time::timeout(Duration::from_secs(30), future)
                .await
                .expect("StoreKit answered through the bridge")
        })
}

#[test]
fn the_built_in_storekit_bridge_answers_without_a_host() {
    let purchases = Purchases::new();
    run(async {
        assert!(purchases.is_available().await.unwrap());
        purchases.initialize().await.unwrap();

        let unknown = Purchase {
            id: "1".to_owned(),
            product_id: "dev.supernsh.purchases.none".to_owned(),
            state: PurchaseState::Purchased,
            receipt: "none".to_owned(),
            purchased_at_ms: None,
        };
        let error = purchases.finish(&unknown).await.unwrap_err();
        assert_eq!(error.kind(), ErrorKind::NotOwned);

        assert!(purchases.pending().await.unwrap().is_empty());
        assert!(purchases.entitlements().await.unwrap().is_empty());
    });
}
