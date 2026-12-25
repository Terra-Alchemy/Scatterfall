#!/bin/bash
# Builds dist/Scatterfall.plugin for Apple and Intel Macs. Does not install it.
# Signs for this Mac only, unless SIGN_ID names a certificate.
set -euo pipefail
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH"
A=aarch64-apple-darwin; X=x86_64-apple-darwin; T="${CARGO_TARGET_DIR:-target}"
cargo build --release --locked -p scatterfall --target $A --target $X

# The build script leaves these a few folders up from its own, and where depends on the Cargo version.
made() { find "$T/$A/release" -name "$1" -type f -print0 | xargs -0 ls -t | head -1; }
RSRC=$(made scatterfall.rsrc); PLIST=$(made scatterfall_Info.plist); PKG=$(made scatterfall_PkgInfo)
[ -s "$RSRC" ] && [ -s "$PLIST" ] && [ -s "$PKG" ] || { echo "Missing plug-in resources" >&2; exit 1; }

OUT=dist/Scatterfall.plugin; C="$OUT/Contents"
rm -rf "$OUT"; mkdir -p "$C/MacOS" "$C/Resources"
cp "$RSRC" "$C/Resources/Scatterfall.rsrc"; cp "$PKG" "$C/PkgInfo"; cp "$PLIST" "$C/Info.plist"
lipo -create "$T/$A/release/libscatterfall.dylib" "$T/$X/release/libscatterfall.dylib" -output "$C/MacOS/Scatterfall"
install_name_tool -id @rpath/Scatterfall "$C/MacOS/Scatterfall" 2>/dev/null
/usr/libexec/PlistBuddy -c 'Set :CFBundleIdentifier com.scatterfall.plugin' "$C/Info.plist"
/usr/libexec/PlistBuddy -c 'Add :CFBundleExecutable string Scatterfall' "$C/Info.plist"
plutil -lint "$C/Info.plist"
codesign --force --options runtime --sign "${SIGN_ID:--}" "$OUT"
codesign --verify --strict --verbose=2 "$OUT"
echo "Built $OUT"
