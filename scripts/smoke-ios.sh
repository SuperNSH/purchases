#!/usr/bin/env bash
set -euo pipefail
app=$(ls -d "$1"/*.app)
id=dev.supernsh.purchases.smoke
udid=$(xcrun simctl list devices available --json |
  jq -r '[.devices | to_entries[] | select(.key | contains("iOS")) | .value[] | select(.name | startswith("iPhone"))][0].udid')
xcrun simctl boot "$udid"
xcrun simctl bootstatus "$udid" -b
xcrun simctl install "$udid" "$app"
xcrun simctl launch "$udid" "$id"
data=$(xcrun simctl get_app_container "$udid" "$id" data)
log=""
for _ in $(seq 90); do
  log=$(find "$data" -name app.log | head -1)
  if [ -n "$log" ] && grep -q "SMOKE done" "$log"; then break; fi
  sleep 2
done
grep SMOKE "$log"
grep -q "SMOKE done" "$log"
grep -q "SMOKE isAvailable ok true" "$log"
grep -q "SMOKE initialize ok" "$log"
grep -q "SMOKE pending ok \[\]" "$log"
grep -q "SMOKE entitlements ok \[\]" "$log"
if grep -q "TIMEOUT\|unexpected" "$log"; then exit 1; fi
