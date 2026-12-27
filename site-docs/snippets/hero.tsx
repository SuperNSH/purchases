import { Purchases } from "nsh-purchases";

const purchases = new Purchases();

export async function unlockPro(): Promise<void> {
  await purchases.initialize();
  const purchase = await purchases.purchase("pro_unlock");
  if (purchase.state === "purchased") await purchases.finish(purchase);
}
