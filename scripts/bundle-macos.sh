#!/bin/bash
# Builds dist/DevTally.app for the Mac this runs on. Needs Rust and Xcode's command line tools.
set -euo pipefail
cd "$(dirname "$0")/.."

[[ $(uname) == Darwin ]] || { echo "這個腳本只能在 macOS 上執行" >&2; exit 1; }

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
app=dist/DevTally.app

cargo build --release --locked --package devtally

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp target/release/devtally "$app/Contents/MacOS/DevTally"
cp crates/app/assets/icon.icns "$app/Contents/Resources/"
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
ditto -c -k --keepParent "$app" "dist/DevTally-$version-$(uname -m).zip"
echo "完成：$app"
