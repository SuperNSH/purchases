use std::{future::Future, time::Duration};

use crate::error::{ErrorKind, PurchasesError};

pub(crate) const QUERY: Duration = Duration::from_secs(60);
pub(crate) const SIGN_IN: Duration = Duration::from_secs(5 * 60);
pub(crate) const SHEET: Duration = Duration::from_secs(30 * 60);

pub(crate) async fn within<F: Future>(
    limit: Duration,
    call: F,
) -> Result<F::Output, PurchasesError> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        tokio::time::timeout(limit, call)
            .await
            .map_err(|_| PurchasesError::new(ErrorKind::Timeout))
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (limit, ErrorKind::Timeout);
        Ok(call.await)
    }
}

pub(crate) async fn answered<T, E>(
    limit: Duration,
    call: impl Future<Output = Result<T, E>>,
    refused: fn(E) -> PurchasesError,
) -> Result<T, PurchasesError> {
    within(limit, call).await?.map_err(refused)
}
