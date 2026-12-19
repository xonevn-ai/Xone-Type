#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP_NAME="XONE Type.app"
BUNDLE_ID="vn.xone.type"
OUT_DIR="$ROOT/target/release"
APP_DIR="$OUT_DIR/$APP_NAME"
CONTENTS_DIR="$APP_DIR/Contents"
MACOS_DIR="$CONTENTS_DIR/MacOS"
RESOURCES_DIR="$CONTENTS_DIR/Resources"

if [[ -z "${XONE_SIGN_IDENTITY:-}" ]]; then
  echo "Lỗi: Chưa đặt biến môi trường XONE_SIGN_IDENTITY." >&2
  echo "Các chứng chỉ ký mã có sẵn trên máy:" >&2
  security find-identity -v -p codesigning >&2 || true
  echo "Ví dụ: XONE_SIGN_IDENTITY=\"Apple Development: ...\" $0" >&2
  exit 1
fi

echo "Building xone-agent (release)..."
cargo build --release --manifest-path "$ROOT/Cargo.toml" -p xone-agent

rm -rf "$APP_DIR"
mkdir -p "$MACOS_DIR" "$RESOURCES_DIR"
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

echo "Signing $APP_DIR with identity: $XONE_SIGN_IDENTITY"
codesign --force --deep --options runtime --sign "$XONE_SIGN_IDENTITY" "$APP_DIR"
codesign --verify --verbose=2 "$APP_DIR"
echo "Done: $APP_DIR"
