use std::{cell::Cell, rc::Rc};

use nsh_core::platform::Lifecycle;
use nsh_core::prelude::*;

use crate::{error::PurchasesError, model::Entitlement, purchases::Purchases};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntitlementsState {
    Checking,
    Ready(Vec<Entitlement>),
    Failed(PurchasesError),
}

#[derive(Clone, Copy)]
pub struct Entitlements {
    state: Signal<EntitlementsState>,
    refresh: Stored<Rc<dyn Fn()>>,
}

impl Entitlements {
    pub fn state(&self) -> EntitlementsState {
        self.state.get()
    }

    pub fn refresh(&self) {
        let check = self.refresh.get();
        check();
    }
}

pub fn use_entitlements(purchases: &Purchases) -> Entitlements {
    let purchases = purchases.clone();
    let owner = Owner::current();
    let state = signal(EntitlementsState::Checking);
    let inflight = stored(None::<Spawned<()>>);
    let gone = Rc::new(Cell::new(false));
    let check: Rc<dyn Fn()> = {
        let gone = Rc::clone(&gone);
        Rc::new(move || {
            if gone.get() {
                return;
            }
            let purchases = purchases.clone();
            let task = owner.run(|| {
                spawn(async move {
                    let answer = match purchases.entitlements().await {
                        Ok(entitlements) => EntitlementsState::Ready(entitlements),
                        Err(error) => EntitlementsState::Failed(error),
                    };
                    state.set(answer);
                })
            });
            drop(inflight.replace(Some(task)));
        })
    };
    let on_foreground = check.clone();
    effect(move || {
        if lifecycle() == Lifecycle::Active {
            on_foreground();
        }
    });
    cleanup({
        let gone = Rc::clone(&gone);
        move || {
            gone.set(true);
            drop(inflight.replace(None));
        }
    });
    Entitlements {
        state,
        refresh: stored(check),
    }
}
