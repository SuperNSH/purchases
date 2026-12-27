use std::{panic::AssertUnwindSafe, thread};

use nsh_core::element::run_on_main_thread;
use tokio::sync::oneshot;
use windows::{
    ApplicationModel::Package,
    Services::Store::{StoreContext, StoreLicense, StoreProduct, StorePurchaseResult},
    System::UserProfile::GlobalizationPreferences,
    Win32::{
        Foundation::{HWND, LPARAM},
        System::{
            Threading::{GetCurrentProcessId, GetCurrentThreadId},
            WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
        },
        UI::{
            Shell::IInitializeWithWindow,
            WindowsAndMessaging::{
                EnumWindows, GW_OWNER, GetForegroundWindow, GetWindow, GetWindowThreadProcessId,
                IsWindowVisible,
            },
        },
    },
    core::{BOOL, GUID, HSTRING, Interface},
};
use windows_collections::IIterable;

use crate::{
    backend::{Backend, BackendFuture},
    bounded::{QUERY, SHEET, within},
    error::{ErrorKind, PurchasesError},
    model::{Entitlement, Product, ProductKind, Purchase, PurchaseState},
    msstore,
    options::PurchaseOptions,
};

const EVERY_ADD_ON: [&str; 3] = ["Durable", "Consumable", "UnmanagedConsumable"];
const CONSUMABLES: [&str; 2] = ["Consumable", "UnmanagedConsumable"];
const STORE_MANAGED: &str = "Consumable";

pub(crate) struct NativeBackend;

fn failed(kind: ErrorKind) -> PurchasesError {
    PurchasesError::new(kind)
}

fn refused(error: windows::core::Error) -> PurchasesError {
    msstore::hresult(error.code().0)
}

fn packaged() -> bool {
    Package::Current().is_ok()
}

struct Apartment {
    owned: bool,
}

impl Apartment {
    fn enter() -> Self {
        // SAFETY: every Ok from RoInitialize is paired with the RoUninitialize in Drop.
        let owned = unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_ok();
        Self { owned }
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        if self.owned {
            // SAFETY: paired with the RoInitialize that set `owned`.
            unsafe { RoUninitialize() };
        }
    }
}

async fn on_store<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, PurchasesError> + Send + 'static,
) -> Result<T, PurchasesError> {
    if !packaged() {
        return Err(failed(ErrorKind::NotAvailable));
    }
    let (sender, receiver) = oneshot::channel();
    thread::Builder::new()
        .name("nsh-purchases-store".into())
        .spawn(move || {
            let _apartment = Apartment::enter();
            let _ = sender.send(work());
        })
        .map_err(|_| failed(ErrorKind::Backend))?;
    within(QUERY, receiver)
        .await?
        .map_err(|_| failed(ErrorKind::Backend))?
}

fn owned_by_this_process(window: HWND) -> bool {
    let mut process = 0u32;
    // SAFETY: GetWindowThreadProcessId only writes through the out pointer, valid for the call.
    let thread = unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
    // SAFETY: GetCurrentProcessId only reads this process's kernel id.
    thread != 0 && process == unsafe { GetCurrentProcessId() }
}

unsafe extern "system" fn first_app_window(window: HWND, found: LPARAM) -> BOOL {
    // SAFETY: EnumWindows passes each live top-level window.
    let visible = unsafe { IsWindowVisible(window) }.as_bool();
    // SAFETY: as above; GetWindow only reads the window's owner.
    let unowned = unsafe { GetWindow(window, GW_OWNER) }.is_err();
    if visible && unowned && owned_by_this_process(window) {
        // SAFETY: `found` is the `isize` that `app_window` passed and still borrows.
        unsafe { *(found.0 as *mut isize) = window.0 as isize };
        return false.into();
    }
    true.into()
}

fn app_window() -> Option<isize> {
    // SAFETY: GetForegroundWindow only reads the window manager's state.
    let front = unsafe { GetForegroundWindow() };
    if !front.0.is_null() && owned_by_this_process(front) {
        return Some(front.0 as isize);
    }
    let mut found = 0isize;
    // SAFETY: the callback writes only to `found`, which outlives the enumeration.
    let _ = unsafe { EnumWindows(Some(first_app_window), LPARAM(&raw mut found as isize)) };
    (found != 0).then_some(found)
}

fn handle(window: isize) -> HWND {
    HWND(window as *mut core::ffi::c_void)
}

fn context_for(window: Option<isize>) -> windows::core::Result<StoreContext> {
    let context = StoreContext::GetDefault()?;
    if let Some(window) = window {
        let owner: IInitializeWithWindow = context.cast()?;
        // SAFETY: `window` is a window of this process; Initialize only stores the handle.
        unsafe { owner.Initialize(handle(window)) }?;
    }
    Ok(context)
}

fn context() -> Result<StoreContext, PurchasesError> {
    context_for(app_window()).map_err(refused)
}

fn kinds(names: &[&str]) -> IIterable<HSTRING> {
    IIterable::from(
        names
            .iter()
            .map(|name| HSTRING::from(*name))
            .collect::<Vec<_>>(),
    )
}

struct Listed {
    store_id: String,
    token: String,
    store_kind: String,
    product: StoreProduct,
}

impl Listed {
    fn read(product: StoreProduct) -> windows::core::Result<Self> {
        Ok(Self {
            store_id: product.StoreId()?.to_string(),
            token: product.InAppOfferToken()?.to_string(),
            store_kind: product.ProductKind()?.to_string(),
            product,
        })
    }

    fn is(&self, id: &str) -> bool {
        self.token == id || self.store_id == id
    }

    fn id(&self) -> String {
        msstore::license_product_id(&self.token, &self.store_id)
    }

    fn subscription(&self) -> windows::core::Result<bool> {
        for sku in self.product.Skus()? {
            if sku.IsSubscription()? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn kind(&self) -> Result<ProductKind, PurchasesError> {
        let subscription = self.subscription().map_err(refused)?;
        msstore::product_kind(&self.store_kind, subscription)
            .ok_or_else(|| failed(ErrorKind::Backend))
    }

    fn acquired_ms(&self) -> Option<u64> {
        for sku in self.product.Skus().ok()? {
            if sku.IsInUserCollection().ok()? {
                let acquired = sku.CollectionData().ok()?.AcquiredDate().ok()?;
                return msstore::unix_ms(acquired.UniversalTime);
            }
        }
        None
    }
}

fn read_all(
    result: windows::Services::Store::StoreProductQueryResult,
) -> Result<Vec<Listed>, PurchasesError> {
    let extended = result.ExtendedError().map_err(refused)?;
    if extended.is_err() {
        return Err(msstore::hresult(extended.0));
    }
    let mut listed = Vec::new();
    let products = result.Products().and_then(|map| map.First());
    for pair in products.map_err(refused)? {
        let product = pair.Value().map_err(refused)?;
        listed.push(Listed::read(product).map_err(refused)?);
    }
    Ok(listed)
}

fn catalog(context: &StoreContext) -> Result<Vec<Listed>, PurchasesError> {
    let result = context
        .GetAssociatedStoreProductsAsync(&kinds(&EVERY_ADD_ON))
        .and_then(|call| call.join())
        .map_err(refused)?;
    read_all(result)
}

fn collection(context: &StoreContext) -> Result<Vec<Listed>, PurchasesError> {
    let result = context
        .GetUserCollectionAsync(&kinds(&CONSUMABLES))
        .and_then(|call| call.join())
        .map_err(refused)?;
    read_all(result)
}

fn find(context: &StoreContext, id: &str) -> Result<Listed, PurchasesError> {
    catalog(context)?
        .into_iter()
        .find(|listed| listed.is(id))
        .ok_or_else(|| failed(ErrorKind::ProductNotFound))
}

fn balance(context: &StoreContext, store_id: &str) -> Result<u32, PurchasesError> {
    let result = context
        .GetConsumableBalanceRemainingAsync(&HSTRING::from(store_id))
        .and_then(|call| call.join())
        .map_err(refused)?;
    let status = result.Status().map_err(refused)?;
    let extended = result.ExtendedError().map_err(refused)?;
    match msstore::fulfillment_outcome(status.0, extended.0) {
        Ok(()) => result.BalanceRemaining().map_err(refused),
        Err(error) if error.kind() == ErrorKind::NotOwned => Ok(0),
        Err(error) => Err(error),
    }
}

fn unfulfilled(context: &StoreContext) -> Result<Vec<Listed>, PurchasesError> {
    let mut waiting = Vec::new();
    for listed in collection(context)? {
        if listed.store_kind != STORE_MANAGED || balance(context, &listed.store_id)? > 0 {
            waiting.push(listed);
        }
    }
    Ok(waiting)
}

struct License {
    sku_store_id: String,
    product_id: String,
    receipt: String,
    expires_at_ms: Option<u64>,
}

impl License {
    fn store_id(&self) -> &str {
        let store_id = self.sku_store_id.split('/').next();
        store_id.unwrap_or(&self.sku_store_id)
    }

    fn is(&self, id: &str) -> bool {
        self.product_id == id || self.store_id() == id
    }
}

fn read_license(license: StoreLicense) -> windows::core::Result<License> {
    let sku_store_id = license.SkuStoreId()?.to_string();
    let token = license.InAppOfferToken()?.to_string();
    Ok(License {
        product_id: msstore::license_product_id(&token, &sku_store_id),
        receipt: license.ExtendedJsonData()?.to_string(),
        expires_at_ms: msstore::expiry_ms(license.ExpirationDate()?.UniversalTime),
        sku_store_id,
    })
}

fn licenses(context: &StoreContext) -> Result<Vec<License>, PurchasesError> {
    let read = || -> windows::core::Result<Vec<License>> {
        let app = context.GetAppLicenseAsync()?.join()?;
        let mut licenses = Vec::new();
        for pair in app.AddOnLicenses()?.First()? {
            licenses.push(read_license(pair.Value()?)?);
        }
        Ok(licenses)
    };
    read().map_err(refused)
}

fn owned_purchase(license: License) -> Purchase {
    Purchase {
        id: license.sku_store_id,
        product_id: license.product_id,
        state: PurchaseState::Restored,
        receipt: license.receipt,
        purchased_at_ms: None,
    }
}

fn now_ms() -> u64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    since.map_or(0, |since| {
        u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
    })
}

fn bought(product_id: String, store_id: &str, kind: ProductKind) -> Purchase {
    let found = context().ok().and_then(|context| match kind {
        ProductKind::Consumable => {
            let listed = collection(&context).ok()?;
            let listed = listed
                .into_iter()
                .find(|listed| listed.store_id == store_id)?;
            let id = msstore::consumable_id(store_id, listed.acquired_ms());
            Some((id, String::new()))
        }
        _ => {
            let owned = licenses(&context).ok()?;
            let license = owned
                .into_iter()
                .find(|license| license.store_id() == store_id)?;
            Some((license.sku_store_id, license.receipt))
        }
    });
    let (id, receipt) = found.unwrap_or_else(|| (store_id.to_owned(), String::new()));
    Purchase {
        id,
        product_id,
        state: PurchaseState::Purchased,
        receipt,
        purchased_at_ms: Some(now_ms()),
    }
}

type Done = oneshot::Sender<Result<(), PurchasesError>>;

fn outcome(result: windows::core::Result<StorePurchaseResult>) -> Result<(), PurchasesError> {
    let result = result.map_err(refused)?;
    let status = result.Status().map_err(refused)?;
    let extended = result.ExtendedError().map_err(refused)?;
    msstore::purchase_outcome(status.0, extended.0)
}

fn open_sheet(window: isize, store_id: &str, done: Done) {
    let asked = context_for(Some(window))
        .and_then(|context| context.RequestPurchaseAsync(&HSTRING::from(store_id)));
    match asked {
        Ok(call) => {
            let _ = call.when(move |result| {
                let _ = done.send(outcome(result));
            });
        }
        Err(error) => {
            let _ = done.send(Err(refused(error)));
        }
    }
}

fn show_sheet(window: isize, store_id: String, done: Done) {
    // SAFETY: GetWindowThreadProcessId only reads the window's owning thread.
    let ui = unsafe { GetWindowThreadProcessId(handle(window), None) };
    // SAFETY: GetCurrentThreadId only reads this thread's id.
    if ui == unsafe { GetCurrentThreadId() } {
        open_sheet(window, &store_id, done);
        return;
    }
    let _ = std::panic::catch_unwind(AssertUnwindSafe(move || {
        drop(run_on_main_thread(move || {
            open_sheet(window, &store_id, done);
        }));
    }));
}

async fn buy(product_id: String, quantity: u32) -> Result<Purchase, PurchasesError> {
    if quantity != 1 {
        return Err(failed(ErrorKind::InvalidArgument));
    }
    let id = product_id.clone();
    let (store_id, kind) = on_store(move || {
        let listed = find(&context()?, &id)?;
        Ok((listed.store_id.clone(), listed.kind()?))
    })
    .await?;
    let window = app_window().ok_or_else(|| failed(ErrorKind::NotAllowed))?;
    let (done, shown) = oneshot::channel();
    show_sheet(window, store_id.clone(), done);
    within(SHEET, shown)
        .await?
        .map_err(|_| failed(ErrorKind::Backend))??;
    on_store(move || Ok(bought(product_id, &store_id, kind))).await
}

fn still_owned(context: &StoreContext, product_id: &str) -> Result<(), PurchasesError> {
    let durable = licenses(context)?
        .iter()
        .any(|license| license.is(product_id));
    if durable
        || unfulfilled(context)?
            .iter()
            .any(|listed| listed.is(product_id))
    {
        Ok(())
    } else {
        Err(failed(ErrorKind::NotOwned))
    }
}

fn fulfill(context: &StoreContext, product_id: &str) -> Result<(), PurchasesError> {
    let listed = find(context, product_id)?;
    if listed.kind()? != ProductKind::Consumable {
        return Err(failed(ErrorKind::InvalidArgument));
    }
    let quantity = if listed.store_kind == STORE_MANAGED {
        balance(context, &listed.store_id)?
    } else {
        1
    };
    if quantity == 0 {
        return Err(failed(ErrorKind::NotOwned));
    }
    let tracking = GUID::new().map_err(refused)?;
    let result = context
        .ReportConsumableFulfillmentAsync(
            &HSTRING::from(listed.store_id.as_str()),
            quantity,
            tracking,
        )
        .and_then(|call| call.join())
        .map_err(refused)?;
    let status = result.Status().map_err(refused)?;
    let extended = result.ExtendedError().map_err(refused)?;
    msstore::fulfillment_outcome(status.0, extended.0)
}

impl Backend for NativeBackend {
    fn is_available(&self) -> BackendFuture<'_, Result<bool, PurchasesError>> {
        Box::pin(async { Ok(packaged()) })
    }

    fn initialize(&self) -> BackendFuture<'_, Result<(), PurchasesError>> {
        Box::pin(on_store(|| context().map(drop)))
    }

    fn products(&self, ids: &[String]) -> BackendFuture<'_, Result<Vec<Product>, PurchasesError>> {
        let ids = ids.to_vec();
        Box::pin(on_store(move || {
            let listed = catalog(&context()?)?;
            let mut products = Vec::new();
            for id in ids {
                let Some(listed) = listed.iter().find(|listed| listed.is(&id)) else {
                    continue;
                };
                let price = listed.product.Price().map_err(refused)?;
                let currency = price.CurrencyCode().map_err(refused)?.to_string();
                products.push(Product {
                    title: listed.product.Title().map_err(refused)?.to_string(),
                    description: listed.product.Description().map_err(refused)?.to_string(),
                    price: price.FormattedPrice().map_err(refused)?.to_string(),
                    currency_code: (!currency.is_empty()).then_some(currency),
                    kind: listed.kind()?,
                    id,
                });
            }
            Ok(products)
        }))
    }

    fn purchase(
        &self,
        product_id: &str,
        options: &PurchaseOptions,
    ) -> BackendFuture<'_, Result<Purchase, PurchasesError>> {
        Box::pin(buy(product_id.to_owned(), options.quantity))
    }

    fn finish(&self, purchase: &Purchase) -> BackendFuture<'_, Result<(), PurchasesError>> {
        let product_id = purchase.product_id.clone();
        Box::pin(on_store(move || still_owned(&context()?, &product_id)))
    }

    fn consume(&self, purchase: &Purchase) -> BackendFuture<'_, Result<(), PurchasesError>> {
        let product_id = purchase.product_id.clone();
        Box::pin(on_store(move || fulfill(&context()?, &product_id)))
    }

    fn restore(&self) -> BackendFuture<'_, Result<Vec<Purchase>, PurchasesError>> {
        Box::pin(on_store(|| {
            let owned = licenses(&context()?)?;
            Ok(owned.into_iter().map(owned_purchase).collect())
        }))
    }

    fn pending(&self) -> BackendFuture<'_, Result<Vec<Purchase>, PurchasesError>> {
        Box::pin(on_store(|| {
            let waiting = unfulfilled(&context()?)?;
            Ok(waiting
                .into_iter()
                .map(|listed| Purchase {
                    id: msstore::consumable_id(&listed.store_id, listed.acquired_ms()),
                    product_id: listed.id(),
                    state: PurchaseState::Purchased,
                    receipt: String::new(),
                    purchased_at_ms: listed.acquired_ms(),
                })
                .collect())
        }))
    }

    fn entitlements(&self) -> BackendFuture<'_, Result<Vec<Entitlement>, PurchasesError>> {
        Box::pin(on_store(|| {
            let owned = licenses(&context()?)?;
            let now = now_ms();
            Ok(owned
                .into_iter()
                .map(|license| Entitlement {
                    product_id: license.product_id,
                    active: license.expires_at_ms.is_none_or(|expires| expires > now),
                    expires_at_ms: license.expires_at_ms,
                })
                .collect())
        }))
    }

    fn country_code(&self) -> BackendFuture<'_, Result<String, PurchasesError>> {
        Box::pin(on_store(|| {
            let region = GlobalizationPreferences::HomeGeographicRegion().map_err(refused)?;
            Ok(region.to_string())
        }))
    }

    fn cancel(&self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run<F: Future>(future: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap()
            .block_on(future)
    }

    #[test]
    fn a_process_without_a_package_has_no_store() {
        let backend = NativeBackend;
        assert!(!run(backend.is_available()).unwrap());
        assert_eq!(
            run(backend.initialize()).unwrap_err().kind(),
            ErrorKind::NotAvailable
        );
        assert_eq!(
            run(backend.products(&["pro_unlock".to_owned()]))
                .unwrap_err()
                .kind(),
            ErrorKind::NotAvailable
        );
        assert_eq!(
            run(backend.purchase("pro_unlock", &PurchaseOptions::default()))
                .unwrap_err()
                .kind(),
            ErrorKind::NotAvailable
        );
        assert_eq!(
            run(backend.entitlements()).unwrap_err().kind(),
            ErrorKind::NotAvailable
        );
    }

    #[test]
    fn a_quantity_the_store_cannot_take_is_refused() {
        let options = PurchaseOptions {
            quantity: 2,
            ..PurchaseOptions::default()
        };
        let error = run(NativeBackend.purchase("coins_100", &options)).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidArgument);
    }
}
