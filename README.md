# DevTally

給開發者用的 macOS App，全部以 Rust 撰寫：看清楚自己在每個專案投入了多少，以及電腦目前的狀態。

需要 macOS 26 以上。所有分析都在本機進行，不修改專案，也不上傳資料。

## 功能

- **專案**：掃描指定資料夾裡的 Git 專案，列出最後提交、我的提交數、估計投入時間和佔用空間。
- **專案細節**：每週提交趨勢、變動最多的檔案、新增與刪除行數、程式語言比例、貢獻者。
- **系統狀態**：處理器、溫度、記憶體、磁碟、網路速度、電池健康度。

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
