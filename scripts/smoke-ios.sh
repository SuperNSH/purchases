#!/usr/bin/env bash
set -euo pipefail
app=$(ls -d "$1"/*.app)
id=dev.supernsh.purchases.smoke
udid=$(xcrun simctl list devices available --json |
  jq -r '[.devices | to_entries[] | select(.key | contains("iOS")) | .value[] | select(.name | startswith("iPhone"))][0].udid')
xcrun simctl boot "$udid"
xcrun simctl bootstatus "$udid" -b
xcrun simctl install "$udid" "$app"
log="$1/console.log"
xcrun simctl launch --console-pty "$udid" "$id" > "$log" 2>&1 &
console=$!
for _ in $(seq 90); do
  if grep -q "SMOKE done" "$log" || ! kill -0 "$console" 2>/dev/null; then break; fi
  sleep 2
done
xcrun simctl terminate "$udid" "$id" || true
kill "$console" 2>/dev/null || true
cat "$log"
if ! grep -q "SMOKE done" "$log"; then
  xcrun simctl spawn "$udid" log show --last 5m --predicate "subsystem == \"$id\"" | tail -50 || true
  find "$HOME/Library/Logs/DiagnosticReports" -name '*.ips' -exec head -80 {} \; || true
fi
grep -q "SMOKE done" "$log"
grep -q "SMOKE isAvailable ok true" "$log"
grep -q "SMOKE initialize ok" "$log"
grep -q "SMOKE purchase ERR_PURCHASES_PRODUCT_NOT_FOUND" "$log"
grep -q "SMOKE pending ok \[\]" "$log"
grep -q "SMOKE entitlements ok \[\]" "$log"
if grep -q "TIMEOUT\|unexpected" "$log"; then exit 1; fi
