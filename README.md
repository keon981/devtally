# DevTally

給開發者用的 macOS App，全部以 Rust 撰寫：看清楚自己在每個專案投入了多少，以及電腦目前的狀態。

需要 macOS 26 以上。所有分析都在本機進行，不上傳資料；只有在你按下「清理」並確認後才會移除檔案。

## 功能

- **專案**：掃描指定資料夾裡的 Git 專案，列出最後提交、我的提交數、估計投入時間和佔用空間。
- **專案細節**：每週提交趨勢、變動最多的檔案、新增與刪除行數、程式語言比例、貢獻者。
- **清理**：專案的 `node_modules`、`target` 等產物，Xcode 的建置資料、裝置支援、封存與模擬器，nvm 和 rustup 的舊版本，以及套件管理工具的快取。
- **系統狀態**：處理器、溫度、記憶體、磁碟、網路速度、電池健康度。

清理前一定會先列出內容。除了模擬器和 Rust 版本必須由原工具直接刪除，其他一律移到垃圾桶。Git 追蹤中的檔案、使用中的 SDK 版本，以及掃描後內容被換過的資料夾都會拒絕清理。

投入時間由提交時間的間隔推算，沒有提交的工作不會算到。

## 建置

需要 [Rust](https://rustup.rs) 和 Xcode 命令列工具（`xcode-select --install`）。

```bash
scripts/bundle-macos.sh
```

完成後打開 `dist/DevTally.app`。推送到 `main` 時，GitHub Actions 也會建置一份，可在該次執行的 Artifacts 下載。下載的版本沒有經過 Apple 公證，第一次開啟要到「系統設定 → 隱私權與安全性」按「仍要打開」。

## 開發

```bash
cargo run -p devtally
```

```bash
cargo test --workspace
```

- `crates/core`：掃描、Git 分析、系統狀態，與介面無關。
- `crates/app`：以 [Dioxus](https://dioxuslabs.com) 製作的視窗介面。
