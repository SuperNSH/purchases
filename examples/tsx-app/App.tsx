import { mount, signal, Text, View } from "nsh";
import { Purchases, PurchasesError, useEntitlements, type EntitlementsState } from "nsh-purchases";
import { memoryBackend } from "nsh-purchases/memory";

const backend = memoryBackend();
const purchases = new Purchases({ backend });

const message = signal("nothing yet");
const ready = signal(false);
const waiting = signal(false);

void purchases.initialize().then(
  () => ready.set(true),
  (error: unknown) => message.set(codeOf(error)),
);

function describe(state: EntitlementsState): string {
  if (state.status === "checking") return "entitlements checking";
  if (state.status === "failed") return `entitlements failed ${state.error.code}`;
  const ids = state.entitlements.map((entitlement) => entitlement.productId);
  return `entitlements ${ids.join(",") || "none"}`;
}

function codeOf(error: unknown): string {
  return error instanceof PurchasesError ? error.code : "unknown error";
}

function App() {
  const entitlements = useEntitlements({ purchases });
  const shown: EntitlementsState = ready() ? entitlements.state() : { status: "checking" };
  const buy = () => {
    purchases.initialize().then(() => {
      waiting.set(true);
      message.set("waiting for the store");
      return purchases.purchase("pro_unlock").then(
        (purchase) => {
          waiting.set(false);
          message.set(`bought ${purchase.productId} (${purchase.state})`);
          entitlements.refresh();
        },
        (error: unknown) => {
          waiting.set(false);
          message.set(codeOf(error));
        },
      );
    });
  };
  const answer = () => {
    message.set(backend.finishPurchase("purchased") ? "answered the store" : "no purchase was waiting");
  };
  return (
    <View class="flex-1 gap-3 p-4">
      <Text testID="title" class="text-foreground">nsh-purchases</Text>
      <Text testID="entitlements" class="text-foreground">{describe(shown)}</Text>
      <Text testID="message" class="text-foreground">{message()}</Text>
      <Text testID="buy" role="button" onPress={buy} class="rounded-(--radius) bg-muted px-3 py-2">
        Buy Pro
      </Text>
      <Text testID="answer" role="button" onPress={answer} class="rounded-(--radius) bg-muted px-3 py-2">
        Answer the store
      </Text>
    </View>
  );
}

mount(App);
