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
grep -E "SMOKE|FATAL EXCEPTION|AndroidRuntime| nsh " logcat.txt || true
grep -q "SMOKE done" logcat.txt
grep -q "SMOKE isAvailable ok true" logcat.txt
grep -q "SMOKE initialize ERR_PURCHASES_NOT_AVAILABLE" logcat.txt
if grep -q "FATAL EXCEPTION" logcat.txt; then exit 1; fi
