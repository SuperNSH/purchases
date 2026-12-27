package dev.supernsh.purchases;

import android.app.Activity;
import android.content.Context;
import android.os.Handler;
import android.os.Looper;

import com.android.billingclient.api.AcknowledgePurchaseParams;
import com.android.billingclient.api.BillingClient;
import com.android.billingclient.api.BillingClientStateListener;
import com.android.billingclient.api.BillingFlowParams;
import com.android.billingclient.api.BillingResult;
import com.android.billingclient.api.ConsumeParams;
import com.android.billingclient.api.GetBillingConfigParams;
import com.android.billingclient.api.PendingPurchasesParams;
import com.android.billingclient.api.ProductDetails;
import com.android.billingclient.api.Purchase;
import com.android.billingclient.api.PurchasesUpdatedListener;
import com.android.billingclient.api.QueryProductDetailsParams;
import com.android.billingclient.api.QueryPurchasesParams;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;
import java.util.function.BiConsumer;
import java.util.function.Consumer;

public final class PurchasesBridge implements PurchasesUpdatedListener {
    private static final int KIND_SUBSCRIPTION = 2;
    private static final int KIND_ONE_TIME = 3;
    private static final int STATE_PURCHASED = 1;
    private static final int STATE_PENDING = 2;

    private static final Handler MAIN = new Handler(Looper.getMainLooper());
    private static PurchasesBridge shared;

    private final BillingClient client;
    private final List<Consumer<BillingResult>> connecting = new ArrayList<>();
    private long buying;
    private String buyingProduct;
    private int buyingKind;

    private static native void onReply(long id, String reply);

    private PurchasesBridge(Context context) {
        client = BillingClient.newBuilder(context)
                .setListener(this)
                .enablePendingPurchases(
                        PendingPurchasesParams.newBuilder().enableOneTimeProducts().enablePrepaidPlans().build())
                .enableAutoServiceReconnection()
                .build();
    }

    public static void call(Context context, Activity activity, long id, String operation, String arguments) {
        MAIN.post(() -> {
            try {
                if (shared == null) {
                    shared = new PurchasesBridge(context);
                }
                shared.run(activity, id, operation, new JSONObject(arguments));
            } catch (JSONException | RuntimeException | LinkageError error) {
                refuse(id, BillingClient.BillingResponseCode.ERROR, String.valueOf(error.getMessage()));
            }
        });
    }

    private void run(Activity activity, long id, String operation, JSONObject arguments) throws JSONException {
        switch (operation) {
            case "cancel":
                buying = 0;
                return;
            case "connect":
                connected(id, () -> answer(id, JSONObject.NULL));
                return;
            case "products": {
                JSONArray wanted = arguments.getJSONArray("ids");
                List<String> ids = new ArrayList<>();
                for (int i = 0; i < wanted.length(); i++) {
                    ids.add(wanted.getString(i));
                }
                connected(id, () -> details(id, ids, (oneTime, subscriptions) -> {
                    JSONArray found = new JSONArray();
                    for (ProductDetails product : oneTime) {
                        found.put(describe(product));
                    }
                    for (ProductDetails product : subscriptions) {
                        found.put(describe(product));
                    }
                    answer(id, found);
                }));
                return;
            }
            case "purchase": {
                String product = arguments.getString("productId");
                int quantity = arguments.getInt("quantity");
                String account = arguments.isNull("account") ? null : arguments.getString("account");
                if (quantity != 1) {
                    refuse(id, BillingClient.BillingResponseCode.DEVELOPER_ERROR,
                            "Play asks the user for the quantity");
                    return;
                }
                connected(id, () -> buy(activity, id, product, account));
                return;
            }
            case "acknowledge": {
                String token = arguments.getString("token");
                connected(id, () -> acknowledge(id, token));
                return;
            }
            case "consume": {
                String token = arguments.getString("token");
                connected(id, () -> consume(id, token));
                return;
            }
            case "restore":
                connected(id, () -> owned(id, purchases -> answerPurchases(id, purchases, false)));
                return;
            case "unfinished":
                connected(id, () -> owned(id, purchases -> answerPurchases(id, purchases, true)));
                return;
            case "entitlements":
                connected(id, () -> owned(id, purchases -> entitlements(id, purchases)));
                return;
            case "country":
                connected(id, () -> country(id));
                return;
            default:
                refuse(id, BillingClient.BillingResponseCode.DEVELOPER_ERROR, "unknown operation");
        }
    }

    private void connected(long id, Runnable work) {
        if (client.isReady()) {
            work.run();
            return;
        }
        connecting.add(result -> {
            if (succeeded(result)) {
                work.run();
            } else {
                refuse(id, result);
            }
        });
        if (connecting.size() > 1) {
            return;
        }
        try {
            client.startConnection(new BillingClientStateListener() {
                @Override
                public void onBillingSetupFinished(BillingResult result) {
                    MAIN.post(() -> finishConnecting(result));
                }

                @Override
                public void onBillingServiceDisconnected() {
                    MAIN.post(() -> finishConnecting(result(BillingClient.BillingResponseCode.SERVICE_DISCONNECTED)));
                }
            });
        } catch (RuntimeException error) {
            finishConnecting(result(BillingClient.BillingResponseCode.ERROR));
        }
    }

    private static BillingResult result(int code) {
        return BillingResult.newBuilder().setResponseCode(code).build();
    }

    private void finishConnecting(BillingResult result) {
        List<Consumer<BillingResult>> waiting = new ArrayList<>(connecting);
        connecting.clear();
        for (Consumer<BillingResult> next : waiting) {
            next.accept(result);
        }
    }

    private static boolean succeeded(BillingResult result) {
        return result.getResponseCode() == BillingClient.BillingResponseCode.OK;
    }

    private void details(long id, List<String> ids, BiConsumer<List<ProductDetails>, List<ProductDetails>> then) {
        query(ids, BillingClient.ProductType.INAPP, (first, oneTime) -> {
            if (!succeeded(first)) {
                refuse(id, first);
                return;
            }
            query(ids, BillingClient.ProductType.SUBS, (second, subscriptions) -> {
                boolean unsupported = second.getResponseCode()
                        == BillingClient.BillingResponseCode.FEATURE_NOT_SUPPORTED;
                if (!succeeded(second) && !unsupported) {
                    refuse(id, second);
                    return;
                }
                then.accept(oneTime, subscriptions);
            });
        });
    }

    private void query(List<String> ids, String type, BiConsumer<BillingResult, List<ProductDetails>> then) {
        List<QueryProductDetailsParams.Product> products = new ArrayList<>();
        for (String productId : ids) {
            products.add(QueryProductDetailsParams.Product.newBuilder()
                    .setProductId(productId)
                    .setProductType(type)
                    .build());
        }
        client.queryProductDetailsAsync(
                QueryProductDetailsParams.newBuilder().setProductList(products).build(),
                (result, found) -> MAIN.post(() -> then.accept(result, found.getProductDetailsList())));
    }

    private static ProductDetails.SubscriptionOfferDetails basePlan(ProductDetails product) {
        List<ProductDetails.SubscriptionOfferDetails> offers = product.getSubscriptionOfferDetails();
        if (offers == null || offers.isEmpty()) {
            return null;
        }
        for (ProductDetails.SubscriptionOfferDetails offer : offers) {
            if (offer.getOfferId() == null) {
                return offer;
            }
        }
        return offers.get(0);
    }

    private static JSONObject describe(ProductDetails product) {
        String price = "";
        String currency = "";
        int kind = KIND_ONE_TIME;
        if (BillingClient.ProductType.SUBS.equals(product.getProductType())) {
            kind = KIND_SUBSCRIPTION;
            ProductDetails.SubscriptionOfferDetails offer = basePlan(product);
            if (offer != null) {
                List<ProductDetails.PricingPhase> phases = offer.getPricingPhases().getPricingPhaseList();
                if (!phases.isEmpty()) {
                    ProductDetails.PricingPhase renewal = phases.get(phases.size() - 1);
                    price = renewal.getFormattedPrice();
                    currency = renewal.getPriceCurrencyCode();
                }
            }
        } else {
            ProductDetails.OneTimePurchaseOfferDetails offer = product.getOneTimePurchaseOfferDetails();
            if (offer != null) {
                price = offer.getFormattedPrice();
                currency = offer.getPriceCurrencyCode();
            }
        }
        return object(
                "id", product.getProductId(),
                "title", product.getName(),
                "description", product.getDescription(),
                "price", price,
                "currency", currency,
                "kind", kind);
    }

    private void buy(Activity activity, long id, String productId, String account) {
        buying = id;
        buyingProduct = productId;
        details(id, List.of(productId), (oneTime, subscriptions) -> {
            if (buying != id) {
                return;
            }
            ProductDetails product = !oneTime.isEmpty() ? oneTime.get(0)
                    : !subscriptions.isEmpty() ? subscriptions.get(0) : null;
            if (product == null) {
                refuse(id, BillingClient.BillingResponseCode.ITEM_UNAVAILABLE, "no such product");
                return;
            }
            buyingKind = BillingClient.ProductType.SUBS.equals(product.getProductType())
                    ? KIND_SUBSCRIPTION : KIND_ONE_TIME;
            BillingFlowParams.ProductDetailsParams.Builder item =
                    BillingFlowParams.ProductDetailsParams.newBuilder().setProductDetails(product);
            String offerToken = null;
            ProductDetails.SubscriptionOfferDetails plan = basePlan(product);
            ProductDetails.OneTimePurchaseOfferDetails single = product.getOneTimePurchaseOfferDetails();
            if (plan != null) {
                offerToken = plan.getOfferToken();
            } else if (single != null) {
                offerToken = single.getOfferToken();
            }
            if (offerToken != null && !offerToken.isEmpty()) {
                item.setOfferToken(offerToken);
            }
            BillingFlowParams.Builder flow =
                    BillingFlowParams.newBuilder().setProductDetailsParamsList(List.of(item.build()));
            if (account != null) {
                flow.setObfuscatedAccountId(account);
            }
            BillingResult launched = client.launchBillingFlow(activity, flow.build());
            if (!succeeded(launched)) {
                buying = 0;
                refuse(id, launched);
            }
        });
    }

    @Override
    public void onPurchasesUpdated(BillingResult result, List<Purchase> purchases) {
        MAIN.post(() -> {
            long id = buying;
            if (id == 0) {
                return;
            }
            if (!succeeded(result)) {
                buying = 0;
                refuse(id, result);
                return;
            }
            if (purchases == null) {
                buying = 0;
                refuse(id, BillingClient.BillingResponseCode.ERROR, "Play reported no purchase");
                return;
            }
            for (Purchase purchase : purchases) {
                if (purchase.getProducts().contains(buyingProduct)) {
                    buying = 0;
                    answer(id, describe(purchase, buyingProduct, buyingKind));
                    return;
                }
            }
        });
    }

    private static final class Owned {
        final Purchase purchase;
        final int kind;

        Owned(Purchase purchase, int kind) {
            this.purchase = purchase;
            this.kind = kind;
        }
    }

    private void owned(long id, Consumer<List<Owned>> then) {
        ownedOfType(BillingClient.ProductType.INAPP, (first, oneTime) -> {
            if (!succeeded(first)) {
                refuse(id, first);
                return;
            }
            ownedOfType(BillingClient.ProductType.SUBS, (second, subscriptions) -> {
                boolean unsupported = second.getResponseCode()
                        == BillingClient.BillingResponseCode.FEATURE_NOT_SUPPORTED;
                if (!succeeded(second) && !unsupported) {
                    refuse(id, second);
                    return;
                }
                List<Owned> all = new ArrayList<>();
                for (Purchase purchase : oneTime) {
                    all.add(new Owned(purchase, KIND_ONE_TIME));
                }
                for (Purchase purchase : subscriptions) {
                    all.add(new Owned(purchase, KIND_SUBSCRIPTION));
                }
                then.accept(all);
            });
        });
    }

    private void ownedOfType(String type, BiConsumer<BillingResult, List<Purchase>> then) {
        client.queryPurchasesAsync(
                QueryPurchasesParams.newBuilder().setProductType(type).build(),
                (result, purchases) -> MAIN.post(() -> then.accept(result, purchases)));
    }

    private static Owned withToken(List<Owned> all, String token) {
        for (Owned owned : all) {
            if (owned.purchase.getPurchaseToken().equals(token)
                    && owned.purchase.getPurchaseState() == Purchase.PurchaseState.PURCHASED) {
                return owned;
            }
        }
        return null;
    }

    private void acknowledge(long id, String token) {
        owned(id, all -> {
            Owned owned = withToken(all, token);
            if (owned == null || owned.purchase.isAcknowledged()) {
                refuse(id, BillingClient.BillingResponseCode.ITEM_NOT_OWNED, "nothing left to acknowledge");
                return;
            }
            client.acknowledgePurchase(
                    AcknowledgePurchaseParams.newBuilder().setPurchaseToken(token).build(),
                    result -> MAIN.post(() -> settle(id, result)));
        });
    }

    private void consume(long id, String token) {
        owned(id, all -> {
            Owned owned = withToken(all, token);
            if (owned == null) {
                refuse(id, BillingClient.BillingResponseCode.ITEM_NOT_OWNED, "not owned");
                return;
            }
            if (owned.kind == KIND_SUBSCRIPTION) {
                refuse(id, BillingClient.BillingResponseCode.DEVELOPER_ERROR, "a subscription is not consumed");
                return;
            }
            client.consumeAsync(
                    ConsumeParams.newBuilder().setPurchaseToken(token).build(),
                    (result, consumed) -> MAIN.post(() -> settle(id, result)));
        });
    }

    private void country(long id) {
        client.getBillingConfigAsync(
                GetBillingConfigParams.newBuilder().build(),
                (result, config) -> MAIN.post(() -> {
                    if (succeeded(result) && config != null) {
                        answer(id, config.getCountryCode());
                    } else {
                        refuse(id, result);
                    }
                }));
    }

    private static void answerPurchases(long id, List<Owned> all, boolean unfinishedOnly) {
        JSONArray found = new JSONArray();
        for (Owned owned : all) {
            if (unfinishedOnly && owned.purchase.isAcknowledged()) {
                continue;
            }
            for (String productId : owned.purchase.getProducts()) {
                found.put(describe(owned.purchase, productId, owned.kind));
            }
        }
        answer(id, found);
    }

    private static void entitlements(long id, List<Owned> all) {
        JSONArray found = new JSONArray();
        for (Owned owned : all) {
            if (owned.purchase.getPurchaseState() != Purchase.PurchaseState.PURCHASED) {
                continue;
            }
            for (String productId : owned.purchase.getProducts()) {
                found.put(object("productId", productId));
            }
        }
        answer(id, found);
    }

    private static JSONObject describe(Purchase purchase, String productId, int kind) {
        int state = purchase.getPurchaseState() == Purchase.PurchaseState.PENDING
                ? STATE_PENDING : STATE_PURCHASED;
        return object(
                "id", purchase.getPurchaseToken(),
                "productId", productId,
                "state", state,
                "kind", kind,
                "receipt", purchase.getOriginalJson(),
                "purchasedAtMs", purchase.getPurchaseTime());
    }

    private static JSONObject object(Object... pairs) {
        JSONObject object = new JSONObject();
        try {
            for (int i = 0; i < pairs.length; i += 2) {
                object.put((String) pairs[i], pairs[i + 1]);
            }
        } catch (JSONException error) {
            throw new IllegalStateException(error);
        }
        return object;
    }

    private static void settle(long id, BillingResult result) {
        if (succeeded(result)) {
            answer(id, JSONObject.NULL);
        } else {
            refuse(id, result);
        }
    }

    private static void answer(long id, Object value) {
        onReply(id, object("ok", value).toString());
    }

    private static void refuse(long id, BillingResult result) {
        refuse(id, result.getResponseCode(), result.getDebugMessage());
    }

    private static void refuse(long id, int code, String message) {
        onReply(id, object("code", code, "message", message).toString());
    }
}
