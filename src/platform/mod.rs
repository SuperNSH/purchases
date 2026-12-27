#[cfg(target_os = "android")]
pub(crate) mod playbilling;
#[cfg(nsh_storekit)]
pub(crate) mod storekit;
#[cfg(not(target_os = "windows"))]
mod unsupported;
#[cfg(target_os = "windows")]
mod windows;

use std::sync::Arc;

use crate::backend::Backend;

pub(crate) fn default_backend() -> Arc<dyn Backend> {
    if let Some(backend) = crate::apple::native_backend() {
        return backend;
    }
    if let Some(backend) = crate::android::native_backend() {
        return backend;
    }
    #[cfg(target_os = "windows")]
    {
        Arc::new(windows::NativeBackend)
    }
    #[cfg(not(target_os = "windows"))]
    {
        Arc::new(unsupported::NativeBackend)
    }
}
