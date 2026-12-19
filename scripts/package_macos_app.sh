#!/usr/bin/env bash
set -euo pipefail
# Biến môi trường:
#   XONE_SIGN_IDENTITY  bắt buộc; "-" là ký tạm (chỉ để thử, không phát hành)
#   XONE_UNIVERSAL=1    dựng cả Apple Silicon lẫn Intel
#   XONE_BUILD_NUMBER   số bản dựng, mặc định 1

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

VERSION="$(sed -n 's/^version = "\(.*\)"$/\1/p' "$ROOT/Cargo.toml" | head -1)"
SETTINGS_VERSION="$(sed -n 's/^version = "\(.*\)"$/\1/p' "$ROOT/apps/settings/src-tauri/Cargo.toml" | head -1)"
BUILD_NUMBER="${XONE_BUILD_NUMBER:-1}"
if [[ -z "$VERSION" || "$VERSION" != "$SETTINGS_VERSION" ]]; then
  echo "Lỗi: phiên bản agent ($VERSION) và Cài đặt ($SETTINGS_VERSION) không khớp." >&2
  exit 1
fi
export MACOSX_DEPLOYMENT_TARGET=13.0

# Developer ID cần dấu thời gian để công chứng; ký tạm thì không có.
SIGN_FLAGS=(--force --options runtime --sign "$XONE_SIGN_IDENTITY")
[[ "$XONE_SIGN_IDENTITY" == "-" ]] || SIGN_FLAGS+=(--timestamp)

# build_bin <tệp Cargo.toml> <thư mục target> <tên binary> <tệp đích> [cờ cargo...]
build_bin() {
  local manifest="$1" target_dir="$2" bin="$3" dest="$4"
  shift 4
  if [[ "${XONE_UNIVERSAL:-0}" == "1" ]]; then
    local arch slices=()
    for arch in aarch64-apple-darwin x86_64-apple-darwin; do
      cargo build --locked --release --target "$arch" --manifest-path "$manifest" "$@"
      slices+=("$target_dir/$arch/release/$bin")
    done
    lipo -create "${slices[@]}" -output "$dest"
  else
    cargo build --locked --release --manifest-path "$manifest" "$@"
    cp "$target_dir/release/$bin" "$dest"
  fi
}

echo "Building settings frontend (production)..."
npm --prefix "$ROOT/apps/settings" run build

rm -rf "$APP_DIR"
mkdir -p "$MACOS_DIR" "$RESOURCES_DIR" "$SETTINGS_MACOS_DIR" "$SETTINGS_RESOURCES_DIR"

echo "Building xone-settings (release)..."
build_bin "$ROOT/apps/settings/src-tauri/Cargo.toml" "$ROOT/apps/settings/src-tauri/target" \
  xone-settings "$SETTINGS_MACOS_DIR/xone-settings" --features custom-protocol

echo "Building xone-agent (release)..."
build_bin "$ROOT/Cargo.toml" "$ROOT/target" xone-agent "$MACOS_DIR/xone-agent" -p xone-agent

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
  <string>${VERSION}</string>
  <key>CFBundleVersion</key>
  <string>${BUILD_NUMBER}</string>
  <key>LSMinimumSystemVersion</key>
  <string>13.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>
</dict>
</plist>
EOF

cp "$ROOT/LICENSE" "$ROOT/NOTICE" "$ROOT/THIRD_PARTY_NOTICES.md" "$RESOURCES_DIR/"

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
  <string>${VERSION}</string>
  <key>CFBundleVersion</key>
  <string>${BUILD_NUMBER}</string>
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
codesign "${SIGN_FLAGS[@]}" "$SETTINGS_APP_DIR"
codesign --verify --verbose=2 "$SETTINGS_APP_DIR"

echo "Signing main app $APP_DIR..."
codesign "${SIGN_FLAGS[@]}" "$APP_DIR"
codesign --verify --deep --strict --verbose=2 "$APP_DIR"
echo "Done: $APP_DIR"
