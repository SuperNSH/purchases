#!/usr/bin/env bash
set -euo pipefail
apk=$1
id=dev.supernsh.purchases.smoke
adb install -r "$apk"
adb logcat -c
adb shell am start -W -n "$id/com.longbridge.nsh.AppActivity"
for _ in $(seq 90); do
  adb logcat -d > logcat.txt
  if grep -q "SMOKE done" logcat.txt; then break; fi
  sleep 2
done
adb shell pm list packages | grep -i -E "vending|gms" || true
grep -E "BillingClient|Finsky" logcat.txt | head -40 || true
grep -E "SMOKE|FATAL EXCEPTION|AndroidRuntime| nsh " logcat.txt || true
grep -q "SMOKE done" logcat.txt
grep -q "SMOKE isAvailable ok true" logcat.txt
for step in initialize products pending entitlements; do
  grep -E -q "SMOKE $step (ok|ERR_PURCHASES_)" logcat.txt
done
grep -E -q "SMOKE purchase ERR_PURCHASES_(NETWORK|PRODUCT_NOT_FOUND)" logcat.txt
if grep -E -q "SMOKE (pending|entitlements) ok \[.+\]|SMOKE [a-zA-Z]+ unexpected|ERR_PURCHASES_TIMEOUT|FATAL EXCEPTION" logcat.txt; then exit 1; fi
