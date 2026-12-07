import { expect, open, test } from "nsh/test";

test("a purchase is answered by the fake store and becomes an entitlement", async () => {
  const app = await open("../App.tsx", { clock: {} });
  await app.waitFor("text:nsh-purchases");
  await app.press("id:buy");
  await app.waitFor("text:waiting for the store");
  await app.press("id:answer");
  await app.waitFor("text:bought pro_unlock (purchased)");
  await app.waitFor("text:entitlements pro_unlock");
  await app.press("id:answer");
  await app.waitFor("text:no purchase was waiting");
  expect(app.texts()).toContain("entitlements pro_unlock");
});
