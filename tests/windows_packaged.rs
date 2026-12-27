#![cfg(target_os = "windows")]

use std::{future::Future, time::Duration};

use nsh_purchases::{ErrorKind, Purchases};

fn run<F: Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap()
        .block_on(async {
            tokio::time::timeout(Duration::from_secs(90), future)
                .await
                .expect("the Microsoft Store answered")
        })
}

#[test]
#[ignore = "needs a process with a package identity; CI registers one"]
fn a_packaged_process_reaches_the_microsoft_store() {
    let purchases = Purchases::new();
    run(async {
        assert!(purchases.is_available().await.unwrap());
        purchases.initialize().await.unwrap();

        let refused = [
            ErrorKind::NotAvailable,
            ErrorKind::NotAllowed,
            ErrorKind::Network,
            ErrorKind::Backend,
            ErrorKind::Timeout,
        ];
        match purchases.products(&["pro_unlock".to_owned()]).await {
            Ok(found) => assert!(found.is_empty(), "an unpublished app sells nothing"),
            Err(error) => {
                println!("products: {} {:?}", error.code(), error.status());
                assert!(refused.contains(&error.kind()), "{error}");
            }
        }
        match purchases.entitlements().await {
            Ok(held) => assert!(held.is_empty(), "an unpublished app grants nothing"),
            Err(error) => {
                println!("entitlements: {} {:?}", error.code(), error.status());
                assert!(refused.contains(&error.kind()), "{error}");
            }
        }
        assert!(!purchases.country_code().await.unwrap().is_empty());
    });
}
