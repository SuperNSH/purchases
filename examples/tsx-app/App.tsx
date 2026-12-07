import { mount, signal, Text, View } from "nsh";
import { Purchases, PurchasesError, type Entitlement } from "nsh-purchases";
import { memoryBackend } from "nsh-purchases/memory";

const backend = memoryBackend();
const purchases = new Purchases({ backend });

const message = signal("nothing yet");
const rights = signal("none");

void purchases.initialize().then(
  () => loadRights(),
  (error: unknown) => message.set(codeOf(error)),
);

function loadRights(): void {
  purchases.entitlements().then(
    (held) => rights.set(describe(held)),
    (error: unknown) => message.set(codeOf(error)),
  );
}

function describe(held: Entitlement[]): string {
  const ids = held.map((entitlement) => entitlement.productId);
  return ids.join(",") || "none";
}

function codeOf(error: unknown): string {
  return error instanceof PurchasesError ? error.code : "unknown error";
}

function App() {
  const buy = () => {
    purchases.initialize().then(() => {
      message.set("waiting for the store");
      return purchases.purchase("pro_unlock").then(
        (purchase) => {
          message.set(`bought ${purchase.productId} (${purchase.state})`);
          loadRights();
        },
        (error: unknown) => message.set(codeOf(error)),
      );
    });
  };
  const answer = () => {
    message.set(backend.finishPurchase("purchased") ? "answered the store" : "no purchase was waiting");
  };
  return (
    <View class="flex-1 gap-3 p-4">
      <Text testID="title" class="text-foreground">nsh-purchases</Text>
      <Text testID="entitlements" class="text-foreground">{`entitlements ${rights()}`}</Text>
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
