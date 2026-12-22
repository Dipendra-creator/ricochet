#!/usr/bin/env bash
# Builds Ricochet.app around the release binary and zips it with `rico`.
# Usage: scripts/package-macos.sh <target> <version> <out.zip>
set -euo pipefail
TARGET="$1"; VERSION="$2"; OUT="$3"
BIN="target/$TARGET/release"
STAGE="$(mktemp -d)"
APP="$STAGE/Ricochet.app"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN/ricochet" "$APP/Contents/MacOS/ricochet"
cp "$BIN/rico" "$STAGE/rico"
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Ricochet</string>
  <key>CFBundleDisplayName</key><string>Ricochet</string>
  <key>CFBundleIdentifier</key><string>dev.ricochet.app</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleExecutable</key><string>ricochet</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
</dict>
</plist>
PLIST
# Ad-hoc signature so Apple Silicon will run it (not notarized).
codesign --force --deep --sign - "$APP"
mkdir -p "$(dirname "$OUT")"
( cd "$STAGE" && ditto -c -k --sequesterRsrc --keepParent Ricochet.app app.zip && zip -q app.zip rico )
mv "$STAGE/app.zip" "$OUT"
echo "Packaged $OUT"
