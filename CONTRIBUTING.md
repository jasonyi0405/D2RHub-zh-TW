# 貢獻指南

感謝你願意改進 D2RHub。

## 開始之前

1. 搜尋現有 Issues 和 Pull Requests，避免重複工作。
2. 對較大的功能或行為變化，先建立 Issue 說明使用場景和預期結果。
3. 從最新 `main` 建立聚焦的功能分支；一個 PR 只解決一個主題。

## 修改原則

- 遵循現有 React、TypeScript 和 Rust 程式碼風格。
- 不夾帶與目標無關的重構、依賴升級或格式化。
- 不提交帳號 Token、登錄檔轉儲、含個人資訊的截圖、本機日誌或產生的建置
  產物。
- 新增連線行為、持久化資料或系統權限時，必須在 PR 中明確說明。
- 使用者可見行為變化應同步更新 README 或開發文件。

## 架構邊界

- 多開編排是不可關閉的核心；系統適配、配置遷移、日誌和 IPC 屬於平台層；其餘能力透過模組登錄檔接入並可獨立啟停。
- 前端業務程式碼不得直接呼叫 `@tauri-apps/api/core` 或 `@tauri-apps/api/event`，統一透過 `src/platform/tauri` 的型別化閘道器存取。
- 設定項按 `src/features/settings/settingsRegistry.ts` 註冊，並由獨立面板承載；不要繼續向設定中心協調器堆疊整塊 JSX。
- 新設定模組應在模組內提供型別化的中英文文案；全域 DOM 文案觀察器只用於相容舊頁面，不能作為新模組的翻譯擴充點。
- 持久化格式必須向後相容。新增或修改配置欄位時，需要提供預設值、冪等遷移和舊版本樣例測試；不能要求使用者手工改配置。
- Windows、程序和視窗相關程式碼留在平台適配層，領域模型不能反向依賴具體功能模組。

## 提交前驗證

按[開發指南](docs/DEVELOPMENT.md)準備同級加工器儲存庫後，在 Hub 根目錄執行：

```powershell
npm ci
python -m pip install -r scripts/publisher-requirements.txt
npm run check
npm run build
npm run build:processor
Set-Location src-tauri
cargo fmt -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked
Set-Location ..
```

PR 描述應包含：

- 解決的問題和行為變化；
- 已執行的驗證命令及結果；
- 必要的脫敏截圖；
- 已知限制或後續工作。

公開 CI 會在 Windows 上重新執行測試和建置，但不能代替本機驗證。

## 授權

除非提交時明確說明並獲得維護者同意，你提交給本專案的貢獻將按專案的
[MIT License](LICENSE) 提供。不要提交你無權再分發的程式碼、模型、圖片、字型或其他
素材。

## 協作行為

請保持尊重、耐心並聚焦技術事實。騷擾、歧視、人身攻擊、洩露他人隱私或惡意干擾
協作的行為不會被接受，維護者可以關閉相關討論或拒絕貢獻。
