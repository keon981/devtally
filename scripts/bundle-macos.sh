#!/bin/bash
# Builds dist/DevTally.app: the Rust engine, its Swift bindings, then the app. Needs Rust and
# Xcode 26 or later.
#
#   --universal     for both Apple silicon and Intel, instead of only the Mac this runs on
#   --engine-only   stop before the app; this is what Xcode and `swift test` need
set -euo pipefail
cd "$(dirname "$0")/.."

[[ $(uname) == Darwin ]] || { echo "這個腳本只能在 macOS 上執行" >&2; exit 1; }

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
app=dist/DevTally.app

architectures=("$(uname -m)")
engine_only=false
for option in "$@"; do
  case $option in
    --universal) architectures=(arm64 x86_64) ;;
    --engine-only) engine_only=true ;;
    *) echo "不認得的選項：$option" >&2; exit 1 ;;
  esac
done

libraries=()
swift_options=(--package-path mac --configuration release)
for architecture in "${architectures[@]}"; do
  target=${architecture/arm64/aarch64}-apple-darwin
  rustup target add "$target"
  cargo build --release --locked --package devtally-ffi --target "$target"
  libraries+=("target/$target/release/libdevtally_ffi.a")
  swift_options+=(--arch "$architecture")
done

# Package.swift links the library from here, whatever it was built for.
mkdir -p mac/EngineFFI
lipo -create "${libraries[@]}" -output mac/EngineFFI/libdevtally_ffi.a
cargo run --release --quiet --locked --package bindgen -- "${libraries[0]}" mac/Sources/Engine --swift-sources
cargo run --release --quiet --locked --package bindgen -- "${libraries[0]}" mac/EngineFFI --headers --modulemap \
  --module-name devtally_ffiFFI --modulemap-filename module.modulemap
$engine_only && exit

swift build "${swift_options[@]}" --product DevTally
binaries=$(swift build "${swift_options[@]}" --show-bin-path)

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$binaries/DevTally" "$app/Contents/MacOS/DevTally"
cp mac/icon.icns "$app/Contents/Resources/"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>DevTally</string>
  <key>CFBundleDisplayName</key><string>DevTally</string>
  <key>CFBundleIdentifier</key><string>io.github.keon981.devtally</string>
  <key>CFBundleExecutable</key><string>DevTally</string>
  <key>CFBundleIconFile</key><string>icon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>CFBundleDevelopmentRegion</key><string>zh-Hant</string>
  <key>CFBundleLocalizations</key><array><string>zh-Hant</string></array>
  <key>LSMinimumSystemVersion</key><string>26.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSDesktopFolderUsageDescription</key><string>用來尋找桌面上的 Git 專案。</string>
  <key>NSDocumentsFolderUsageDescription</key><string>用來尋找文件資料夾裡的 Git 專案。</string>
  <key>NSDownloadsFolderUsageDescription</key><string>用來尋找下載資料夾裡的 Git 專案。</string>
</dict>
</plist>
PLIST
plutil -lint "$app/Contents/Info.plist"

# Ad-hoc signature: enough to run locally. Sharing it needs a Developer ID and notarisation.
codesign --force --sign - "$app"
codesign --verify --strict "$app"
lipo -archs "$app/Contents/MacOS/DevTally"
ditto -c -k --keepParent "$app" "dist/DevTally-$version.zip"
echo "完成：$app"
