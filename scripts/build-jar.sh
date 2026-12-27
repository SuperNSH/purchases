#!/usr/bin/env bash
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
A="$ROOT/android"
BILLING=9.2.1
BILLING_SHA256=6b337b7c7231ac09fa0eb60d7dba45d4f33f1912875192d2a5ec282c136ddbbb
SDK=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}
PLATFORM=${NSH_PURCHASES_ANDROID_PLATFORM:-$(ls -d "$SDK"/platforms/android-* | sort -V | tail -1)}
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$WORK/classes" "$WORK/billing"
curl -fsSL -o "$WORK/billing.aar" \
  "https://dl.google.com/android/maven2/com/android/billingclient/billing/$BILLING/billing-$BILLING.aar"
echo "$BILLING_SHA256  $WORK/billing.aar" | shasum -a 256 -c - >/dev/null
unzip -q "$WORK/billing.aar" classes.jar -d "$WORK/billing"
javac --release 11 -Xlint:all,-deprecation,-classfile -Werror \
  -cp "$PLATFORM/android.jar:$WORK/billing/classes.jar" \
  -d "$WORK/classes" $(find "$A/src" -name '*.java')
rm -f "$A/nsh-purchases.jar"
(cd "$WORK/classes" && find . -exec touch -t 202601010000 {} + && zip -qrX "$A/nsh-purchases.jar" .)
"$ROOT/scripts/jar-sources.sh" > "$A/nsh-purchases.jar.sources"
echo "built $A/nsh-purchases.jar"
