#!/usr/bin/env bash
# Dựng bản phát hành macOS: app universal đã ký, công chứng, đóng .dmg.
#
#   XONE_SIGN_IDENTITY   "Developer ID Application: ..." (hoặc mã băm); "-" là bản thử, bỏ qua công chứng
# Công chứng bằng MỘT trong hai cách:
#   XONE_NOTARY_PROFILE  hồ sơ đã lưu bằng: xcrun notarytool store-credentials <tên>
#   APPLE_API_KEY_PATH + APPLE_API_KEY_ID + APPLE_API_ISSUER_ID   (dùng trên CI)
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/target/release/XONE Type.app"
DIST="$ROOT/target/dist"
VERSION="$(sed -n 's/^version = "\(.*\)"$/\1/p' "$ROOT/Cargo.toml" | head -1)"
: "${XONE_SIGN_IDENTITY:?Chưa đặt XONE_SIGN_IDENTITY}"

TEST_BUILD=0
NOTARY=()
if [[ "$XONE_SIGN_IDENTITY" == "-" ]]; then
  TEST_BUILD=1
elif [[ -n "${XONE_NOTARY_PROFILE:-}" ]]; then
  NOTARY=(--keychain-profile "$XONE_NOTARY_PROFILE")
elif [[ -n "${APPLE_API_KEY_PATH:-}" && -n "${APPLE_API_KEY_ID:-}" && -n "${APPLE_API_ISSUER_ID:-}" ]]; then
  NOTARY=(--key "$APPLE_API_KEY_PATH" --key-id "$APPLE_API_KEY_ID" --issuer "$APPLE_API_ISSUER_ID")
else
  echo "Lỗi: chưa có thông tin công chứng (XONE_NOTARY_PROFILE hoặc bộ APPLE_API_*)." >&2
  exit 1
fi

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

# Không dựa vào mã thoát của notarytool: đọc trạng thái, và in nhật ký của Apple khi bị từ chối.
notarize() {
  local out id status
  out="$(xcrun notarytool submit "$1" "${NOTARY[@]}" --wait --timeout 30m --output-format json)" || true
  status="$(plutil -extract status raw -o - - <<<"$out" 2>/dev/null || true)"
  id="$(plutil -extract id raw -o - - <<<"$out" 2>/dev/null || true)"
  echo "Công chứng $(basename "$1"): $status ($id)"
  if [[ "$status" != "Accepted" ]]; then
    echo "$out" >&2
    [[ -z "$id" ]] || xcrun notarytool log "$id" "${NOTARY[@]}" >&2 || true
    return 1
  fi
}

XONE_UNIVERSAL=1 "$ROOT/scripts/package_macos_app.sh"

for bin in "$APP/Contents/MacOS/xone-agent" \
  "$APP/Contents/Helpers/XONE Type Settings.app/Contents/MacOS/xone-settings"; do
  archs="$(lipo -archs "$bin")"
  if [[ "$archs" != *arm64* || "$archs" != *x86_64* ]]; then
    echo "Lỗi: $bin chỉ có: $archs" >&2
    exit 1
  fi
done

if [[ "$TEST_BUILD" == 0 ]]; then
  ditto -c -k --keepParent "$APP" "$TMP/app.zip"
  notarize "$TMP/app.zip"
  xcrun stapler staple "$APP"
fi

mkdir -p "$DIST" "$TMP/dmg"
SUFFIX=""
[[ "$TEST_BUILD" == 0 ]] || SUFFIX="-thu-nghiem"
NAME="XONE-Type-$VERSION-macOS$SUFFIX.dmg"
DMG="$DIST/$NAME"
ditto "$APP" "$TMP/dmg/XONE Type.app"
ln -s /Applications "$TMP/dmg/Applications"
rm -f "$DMG" "$DMG.sha256"
hdiutil create -quiet -volname "XONE Type $VERSION" -srcfolder "$TMP/dmg" -fs HFS+ -format UDZO "$DMG"

if [[ "$TEST_BUILD" == 0 ]]; then
  codesign --force --timestamp --sign "$XONE_SIGN_IDENTITY" "$DMG"
  notarize "$DMG"
  xcrun stapler staple "$DMG"
  spctl --assess --type open --context context:primary-signature --verbose=2 "$DMG"
  spctl --assess --type execute --verbose=2 "$APP"
fi

(cd "$DIST" && shasum -a 256 "$NAME" > "$NAME.sha256")
echo "Xong: $DMG"
