use nsh_purchases::{PurchaseOptions, PurchaseState, Purchases, PurchasesError};

pub async fn unlock_pro(purchases: &Purchases) -> Result<(), PurchasesError> {
    purchases.initialize().await?;
    let purchase = purchases
        .purchase("pro_unlock", PurchaseOptions::default())
        .await?;
    if purchase.state == PurchaseState::Purchased {
        purchases.finish(&purchase).await?;
    }
    Ok(())
}
