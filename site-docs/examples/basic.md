---
title: Basic Store Screen
summary: A buy button on the fake store, with a second button that plays the store's answer.
---

The fake store holds a purchase open until you answer it, like a real payment sheet. `Buy Pro` starts the purchase and `Approve` answers it.

```tsx
import { mount, signal, Text, View } from "nsh";
import { memoryBackend, Purchases, PurchasesError } from "nsh-purchases";

const store = memoryBackend();
const purchases = new Purchases({ backend: store });
const status = signal("idle");

function buy() {
  status.set("waiting for the store");
  purchases
    .initialize()
    .then(() => purchases.purchase("pro_unlock"))
    .then((purchase) => purchases.finish(purchase))
    .then(
      () => status.set("bought"),
      (error: unknown) => status.set(error instanceof PurchasesError ? error.code : "unknown error"),
    );
}

function App() {
  return (
    <View class="flex-1 gap-3 p-4">
      <Text>{status()}</Text>
      <Text role="button" onPress={buy}>Buy Pro</Text>
      <Text role="button" onPress={() => store.finishPurchase("purchased")}>Approve</Text>
    </View>
  );
}

mount(App);
```

```rust
use std::sync::Arc;

use nsh_core::prelude::*;
use nsh_purchases::{FakeBackend, PurchaseOptions, Purchases};

pub fn store_screen() -> impl IntoElement {
    let store = FakeBackend::new();
    let purchases = Purchases::with_backend(Arc::new(store.clone()));
    let owner = Owner::current();
    let status = signal("idle".to_owned());
    let inflight = stored(None::<Spawned<()>>);

    let buy = move || {
        let purchases = purchases.clone();
        status.set("waiting for the store".to_owned());
        let task = owner.run(|| {
            spawn(async move {
                let outcome = async {
                    purchases.initialize().await?;
                    let purchase = purchases
                        .purchase("pro_unlock", PurchaseOptions::default())
                        .await?;
                    purchases.finish(&purchase).await
                }
                .await;
                status.set(match outcome {
                    Ok(()) => "bought".to_owned(),
                    Err(error) => error.code().to_owned(),
                });
            })
        });
        drop(inflight.replace(Some(task)));
    };

    let approve = move || {
        if let Some(purchase) = store.prepared_purchase() {
            store.finish_purchase(Ok(purchase));
        }
    };

    view()
        .flex_1()
        .gap_4()
        .p_6()
        .child(text(move || status.get()))
        .child(
            view()
                .role(AccessibilityRole::Button)
                .label("Buy Pro")
                .on_press(buy)
                .child(text("Buy Pro")),
        )
        .child(
            view()
                .role(AccessibilityRole::Button)
                .label("Approve")
                .on_press(approve)
                .child(text("Approve")),
        )
}
```

Fuller versions live in the repo: the [TSX demo](https://github.com/SuperNSH/purchases/blob/master/examples/demo/App.tsx) and the [Rust example](https://github.com/SuperNSH/purchases/blob/master/examples/rust-app/src/lib.rs).
