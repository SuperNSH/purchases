use std::{
    sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError},
    time::Duration,
};

use tokio::sync::oneshot;

use crate::{
    backend::Backend,
    error::{ErrorKind, PurchasesError},
    model::{Entitlement, Product, Purchase},
    options::PurchaseOptions,
};

type Answer = Result<Purchase, PurchasesError>;

#[derive(Default)]
struct Gate {
    locked: Mutex<GateState>,
}

#[derive(Default)]
struct GateState {
    busy: bool,
    next_id: u64,
    owner: Option<u64>,
    waiting: Option<oneshot::Sender<Answer>>,
    initialized: bool,
}

impl Gate {
    fn lock(&self) -> MutexGuard<'_, GateState> {
        self.locked.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Clone)]
pub struct Purchases {
    backend: Arc<dyn Backend>,
    state: Arc<Gate>,
}

impl Purchases {
    pub fn new() -> Self {
        static PLATFORM: OnceLock<Purchases> = OnceLock::new();
        PLATFORM
            .get_or_init(|| Self::from_backend(crate::platform::default_backend()))
            .clone()
    }

    pub fn with_backend(backend: Arc<dyn Backend>) -> Self {
        Self::from_backend(backend)
    }

    fn from_backend(backend: Arc<dyn Backend>) -> Self {
        Self {
            backend,
            state: Arc::new(Gate::default()),
        }
    }

    pub async fn is_available(&self) -> Result<bool, PurchasesError> {
        self.backend.is_available().await
    }

    pub async fn initialize(&self) -> Result<(), PurchasesError> {
        if self.state.lock().initialized {
            return Ok(());
        }
        self.backend.initialize().await?;
        self.state.lock().initialized = true;
        Ok(())
    }

    pub async fn products(&self, ids: &[String]) -> Result<Vec<Product>, PurchasesError> {
        if ids.is_empty() {
            return Err(PurchasesError::new(ErrorKind::InvalidArgument));
        }
        self.require_ready()?;
        self.backend.products(ids).await
    }

    pub async fn purchase(
        &self,
        product_id: &str,
        options: PurchaseOptions,
    ) -> Result<Purchase, PurchasesError> {
        if product_id.trim().is_empty()
            || options.quantity == 0
            || options.timeout == Some(Duration::ZERO)
        {
            return Err(PurchasesError::new(ErrorKind::InvalidArgument));
        }
        self.require_ready()?;
        let (sender, receiver) = oneshot::channel();
        let generation = {
            let mut gate = self.state.lock();
            if gate.busy {
                return Err(PurchasesError::new(ErrorKind::InProgress));
            }
            gate.busy = true;
            let generation = gate.next_id;
            gate.next_id += 1;
            gate.owner = Some(generation);
            gate.waiting = Some(sender);
            generation
        };
        let mut owner = Owner {
            backend: Arc::clone(&self.backend),
            state: Arc::clone(&self.state),
            generation,
            armed: true,
        };
        let call = self.backend.purchase(product_id, &options);
        #[cfg(not(target_arch = "wasm32"))]
        let answer = match options.timeout {
            Some(timeout) => {
                tokio::select! {
                    answer = receiver => {
                        answer.unwrap_or_else(|_| Err(PurchasesError::new(ErrorKind::Backend)))
                    }
                    answer = call => answer,
                    _ = tokio::time::sleep(timeout) => {
                        Err(PurchasesError::new(ErrorKind::Timeout))
                    }
                }
            }
            None => tokio::select! {
                answer = receiver => {
                    answer.unwrap_or_else(|_| Err(PurchasesError::new(ErrorKind::Backend)))
                }
                answer = call => answer,
            },
        };
        #[cfg(target_arch = "wasm32")]
        let answer = tokio::select! {
            answer = receiver => {
                answer.unwrap_or_else(|_| Err(PurchasesError::new(ErrorKind::Backend)))
            }
            answer = call => answer,
        };
        owner.armed = false;
        release(&self.state, generation);
        answer
    }

    pub async fn finish(&self, purchase: &Purchase) -> Result<(), PurchasesError> {
        self.require_ready()?;
        self.backend.finish(purchase).await
    }

    pub async fn consume(&self, purchase: &Purchase) -> Result<(), PurchasesError> {
        self.require_ready()?;
        self.backend.consume(purchase).await
    }

    pub async fn restore(&self) -> Result<Vec<Purchase>, PurchasesError> {
        self.require_ready()?;
        self.backend.restore().await
    }

    pub async fn pending(&self) -> Result<Vec<Purchase>, PurchasesError> {
        self.require_ready()?;
        self.backend.pending().await
    }

    pub async fn entitlements(&self) -> Result<Vec<Entitlement>, PurchasesError> {
        self.require_ready()?;
        self.backend.entitlements().await
    }

    pub async fn country_code(&self) -> Result<String, PurchasesError> {
        self.require_ready()?;
        self.backend.country_code().await
    }

    pub async fn cancel(&self) -> Result<bool, PurchasesError> {
        let (waiting, busy) = {
            let mut gate = self.state.lock();
            (gate.waiting.take(), gate.busy)
        };
        if let Some(sender) = waiting {
            let _ = sender.send(Err(PurchasesError::new(ErrorKind::Cancelled)));
        }
        if busy {
            self.backend.cancel();
        }
        Ok(busy)
    }

    fn require_ready(&self) -> Result<(), PurchasesError> {
        if self.state.lock().initialized {
            Ok(())
        } else {
            Err(PurchasesError::new(ErrorKind::NotInitialized))
        }
    }
}

impl Default for Purchases {
    fn default() -> Self {
        Self::new()
    }
}

fn release(state: &Gate, generation: u64) {
    let mut gate = state.lock();
    if gate.owner == Some(generation) {
        gate.busy = false;
        gate.owner = None;
        gate.waiting = None;
    }
}

struct Owner {
    backend: Arc<dyn Backend>,
    state: Arc<Gate>,
    generation: u64,
    armed: bool,
}

impl Drop for Owner {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        release(&self.state, self.generation);
        self.backend.cancel();
    }
}
