#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP_NAME="XONE Type.app"
BUNDLE_ID="vn.xone.type"
SETTINGS_APP_NAME="XONE Type Settings.app"
SETTINGS_BUNDLE_ID="vn.xone.type.settings"

OUT_DIR="$ROOT/target/release"
APP_DIR="$OUT_DIR/$APP_NAME"
CONTENTS_DIR="$APP_DIR/Contents"
MACOS_DIR="$CONTENTS_DIR/MacOS"
RESOURCES_DIR="$CONTENTS_DIR/Resources"
HELPERS_DIR="$CONTENTS_DIR/Helpers"
SETTINGS_APP_DIR="$HELPERS_DIR/$SETTINGS_APP_NAME"
SETTINGS_CONTENTS_DIR="$SETTINGS_APP_DIR/Contents"
SETTINGS_MACOS_DIR="$SETTINGS_CONTENTS_DIR/MacOS"
SETTINGS_RESOURCES_DIR="$SETTINGS_CONTENTS_DIR/Resources"

if [[ -z "${XONE_SIGN_IDENTITY:-}" ]]; then
  echo "Lỗi: Chưa đặt biến môi trường XONE_SIGN_IDENTITY." >&2
  echo "Các chứng chỉ ký mã có sẵn trên máy:" >&2
  security find-identity -v -p codesigning >&2 || true
  echo "Ví dụ: XONE_SIGN_IDENTITY=\"Developer ID Application: ...\" $0" >&2
  exit 1
fi

echo "Building settings frontend (production)..."
npm --prefix "$ROOT/apps/settings" run build

echo "Building xone-settings (release)..."
cargo build --release --features custom-protocol --manifest-path "$ROOT/apps/settings/src-tauri/Cargo.toml"

echo "Building xone-agent (release)..."
cargo build --release --manifest-path "$ROOT/Cargo.toml" -p xone-agent

rm -rf "$APP_DIR"
mkdir -p "$MACOS_DIR" "$RESOURCES_DIR" "$SETTINGS_MACOS_DIR" "$SETTINGS_RESOURCES_DIR"

cp "$ROOT/apps/settings/src-tauri/target/release/xone-settings" "$SETTINGS_MACOS_DIR/xone-settings"
cp "$ROOT/apps/settings/src-tauri/icons/icon.icns" "$SETTINGS_RESOURCES_DIR/icon.icns"
cp "$ROOT/apps/settings/src-tauri/icons/icon.icns" "$RESOURCES_DIR/icon.icns"

cat > "$SETTINGS_CONTENTS_DIR/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key>
  <string>vi</string>
  <key>CFBundleExecutable</key>
  <string>xone-settings</string>
  <key>CFBundleIdentifier</key>
  <string>${SETTINGS_BUNDLE_ID}</string>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>CFBundleName</key>
  <string>XONE Type Settings</string>
  <key>CFBundleDisplayName</key>
  <string>Cài đặt XONE Type</string>
  <key>CFBundleIconFile</key>
  <string>icon</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>0.1.0</string>
  <key>CFBundleVersion</key>
  <string>1</string>
  <key>LSMinimumSystemVersion</key>
  <string>13.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>
</dict>
</plist>
EOF

cp "$OUT_DIR/xone-agent" "$MACOS_DIR/xone-agent"

cat > "$CONTENTS_DIR/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key>
  <string>vi</string>
  <key>CFBundleExecutable</key>
  <string>xone-agent</string>
  <key>CFBundleIdentifier</key>
  <string>${BUNDLE_ID}</string>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>CFBundleName</key>
  <string>XONE Type</string>
  <key>CFBundleDisplayName</key>
  <string>XONE Type</string>
  <key>CFBundleIconFile</key>
  <string>icon</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>0.1.0</string>
  <key>CFBundleVersion</key>
  <string>1</string>
  <key>LSMinimumSystemVersion</key>
  <string>13.0</string>
  <key>LSUIElement</key>
  <true/>
</dict>
</plist>
EOF

echo "Copying Xone stickers into $RESOURCES_DIR/stickers..."
mkdir -p "$RESOURCES_DIR/stickers"
cp -R "$ROOT/assets/stickers/xone/." "$RESOURCES_DIR/stickers/"

echo "Signing nested app $SETTINGS_APP_DIR..."
codesign --force --options runtime --sign "$XONE_SIGN_IDENTITY" "$SETTINGS_APP_DIR"
codesign --verify --verbose=2 "$SETTINGS_APP_DIR"

echo "Signing main app $APP_DIR..."
codesign --force --options runtime --sign "$XONE_SIGN_IDENTITY" "$APP_DIR"
codesign --verify --verbose=2 "$APP_DIR"
echo "Done: $APP_DIR"
