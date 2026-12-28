# DevTally

給開發者用的 macOS App：看清楚自己在每個專案投入了多少、清掉開發留下的垃圾，並隨時掌握電腦的狀態。

介面是原生 SwiftUI，掃描、分析與清理的核心以 Rust 撰寫。需要 macOS 26 以上。所有分析都在本機進行，不上傳資料（唯一的對外連線是手動查詢公開 IP）；只有在你按下「清理」並確認後才會移除檔案。

## 功能

- **專案**：掃描指定資料夾裡的 Git 專案，列出最後提交、我的提交數、估計投入時間和佔用空間。
- **專案細節**：每日提交的方格圖、變動最多的檔案、新增與刪除行數、程式語言比例、貢獻者。
- **清理**：專案的 `node_modules`、`target` 等產物，Xcode 的建置資料、裝置支援、封存與模擬器，nvm 和 rustup 的舊版本，以及套件管理工具的快取。
- **系統狀態**：處理器、溫度、記憶體、磁碟、網路速度與累計流量、電池健康度、本機與代理 IP，以及專案佔用的空間和語言比例。
- **選單列**：常駐顯示即時狀態，關閉視窗後繼續執行，可在設定中關閉。
- **外觀**：跟隨系統，或固定為淺色、深色；玻璃效果可跟隨系統，或固定為透明、染色、不透明。

清理前一定會先列出內容。除了模擬器和 Rust 版本必須由原工具直接刪除，其他一律移到垃圾桶。Git 追蹤中的檔案、使用中的 SDK 版本，以及掃描後內容被換過的資料夾都會拒絕清理。

投入時間由提交時間的間隔推算，沒有提交的工作不會算到。

## 下載

到 [Actions](https://github.com/keon981/devtally/actions/workflows/macos.yml) 打開最新一次成功的建置，在 Artifacts 下載 `DevTally`，M 系列晶片和 Intel 都適用。App 沒有經過 Apple 公證，第一次開啟要到「系統設定 → 隱私權與安全性」按「仍要打開」。

## 建置

需要 Xcode 26 以上和 [Rust](https://rustup.rs)。

```bash
scripts/bundle-macos.sh
```

完成後打開 `dist/DevTally.app`。預設只給目前這台 Mac 用，加上 `--universal` 則同時支援 M 系列晶片和 Intel。

## 開發

| 位置 | 內容 |
|---|---|
| `mac/` | SwiftUI 介面 |
| `crates/core` | 掃描、Git 分析、清理、系統狀態，與介面無關 |
| `crates/ffi` | 核心開放給 Swift 的介面，由 [UniFFI](https://github.com/mozilla/uniffi-rs) 產生 Swift 程式碼 |

用 Xcode 開發前，以及每次改過 Rust 之後，先執行：

```bash
scripts/bundle-macos.sh --engine-only
```

接著用 Xcode 打開 `mac/Package.swift` 即可。只改介面時，存檔後直接在 Xcode 執行就好。

測試：

```bash
cargo test --workspace
```

```bash
swift test --package-path mac
```
