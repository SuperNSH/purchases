use std::time::Duration;

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PurchaseOptions {
    pub quantity: u32,
    pub application_username: Option<String>,
    pub timeout: Option<Duration>,
}

impl Default for PurchaseOptions {
    fn default() -> Self {
        Self {
            quantity: 1,
            application_username: None,
            timeout: None,
        }
    }
}
