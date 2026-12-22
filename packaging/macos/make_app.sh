#!/usr/bin/env bash
# Adapted from OxyLayer for the OxyShape bundle and icon.
set -euo pipefail

version=${1:?pass the workspace version}
numeric=${version%%-*}
bundle="dist/macos/OxyShape.app"
mkdir -p "$bundle/Contents/MacOS"

executable="$bundle/Contents/MacOS/OxyShape"
lipo -create \
  target/aarch64-apple-darwin/dist/oxyshape \
  target/x86_64-apple-darwin/dist/oxyshape \
  -output "$executable"
lipo "$executable" -verify_arch arm64 x86_64
cat > "$bundle/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "https://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
  <dict>
    <key>CFBundleExecutable</key>
    <string>OxyShape</string>
    <key>CFBundleIdentifier</key>
    <string>io.github.crisprintsstuff.OxyShape</string>
    <key>CFBundleName</key>
    <string>OxyShape</string>
    <key>CFBundleIconFile</key>
    <string>OxyShape.icns</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>$numeric</string>
    <key>CFBundleVersion</key>
    <string>$numeric</string>
    <key>LSMinimumSystemVersion</key>
    <string>11.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
  </dict>
</plist>
PLIST
mkdir -p "$bundle/Contents/Resources"
cp README.md LICENSE-MIT LICENSE-APACHE "$bundle/Contents/Resources/"
iconset="dist/OxyShape.iconset"
mkdir -p "$iconset"
for pixels in 16 32 128 256 512; do
    sips -z "$pixels" "$pixels" packaging/icons/oxyshape.png --out "$iconset/icon_${pixels}x${pixels}.png" >/dev/null
    double=$((pixels * 2))
    sips -z "$double" "$double" packaging/icons/oxyshape.png --out "$iconset/icon_${pixels}x${pixels}@2x.png" >/dev/null
done
iconutil -c icns "$iconset" -o "$bundle/Contents/Resources/OxyShape.icns"
plutil -lint "$bundle/Contents/Info.plist"
codesign --force --sign - "$bundle"
codesign --verify --strict "$bundle"
test "$("$executable" --version)" = "OxyShape $version"
ln -sfn /Applications dist/macos/Applications
dmg="dist/OxyShape-$version-macos-universal.dmg"
# On hosted runners hdiutil can temporarily report "Resource busy".
for attempt in 1 2 3 4 5; do
  if hdiutil create -ov -volname OxyShape -srcfolder dist/macos -format UDZO "$dmg" &&
     hdiutil verify "$dmg"; then
    exit 0
  fi
  if (( attempt < 5 )); then
    echo "DMG attempt $attempt failed. Retrying in $((attempt * 5)) seconds." >&2
    sleep $((attempt * 5))
  fi
done
exit 1
