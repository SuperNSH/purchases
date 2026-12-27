import { mount, signal, Text, View } from "nsh";
import { Purchases, PurchasesError } from "nsh-purchases";
import { rustBackend } from "nsh-purchases/rust";

const purchases = new Purchases({ backend: rustBackend() });
const status = signal("running");

async function step(name: string, run: () => Promise<unknown>): Promise<void> {
  try {
    console.log(`SMOKE ${name} ok ${JSON.stringify(await run()) ?? ""}`);
  } catch (error: unknown) {
    console.log(`SMOKE ${name} ${error instanceof PurchasesError ? error.code : `unexpected ${String(error)}`}`);
  }
}

void (async () => {
  await step("isAvailable", () => purchases.isAvailable());
  await step("initialize", () => purchases.initialize());
  await step("products", () => purchases.products(["pro_unlock"]));
  await step("purchase", () => purchases.purchase("pro_unlock"));
  await step("pending", () => purchases.pending());
  await step("entitlements", () => purchases.entitlements());
  console.log("SMOKE done");
  status.set("done");
})();

mount(() => (
  <View class="flex-1 items-center justify-center bg-background">
    <Text testID="status" class="text-foreground">
      {status()}
    </Text>
  </View>
));
