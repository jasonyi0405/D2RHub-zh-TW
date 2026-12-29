# 模組化單體重構驗收記錄

本記錄是架構變更的驗收清單。最近一次執行結果見 [2026-09-28 整理記錄](review-2026-09-28.md)，各項邊界的當前歸屬見 [架構說明](architecture.md)。D2RHub 是編譯期組合、統一發布的 Windows
模組化單體，不提供第三方 SDK，不動態載入 DLL，也不拆分微服務。

## 自動驗收

| 階段 | 已建立的可驗證邊界 |
| --- | --- |
| 1 基線 | 前端、Rust、Release 建置和無副作用啟動冒煙；真實遊戲驗收單獨列為人工門禁 |
| 2 後端分層 | `domain`、`application`、`infrastructure`、`commands` 分層；系統命令只做 IPC 轉換，Windows 實現位於基礎設施 |
| 3 核心模型 | 帳號、執行個體、啟動方案、取消代次、帳號/目錄/宿主租約由多開核心統一管理 |
| 4 能力協議 | 靜態能力清單宣告 ID、版本、分類、依賴、配置版本、設定入口、命令、事件、生命週期和健康狀態 |
| 5 配置相容 | v0-v9 樣本遷移、未知欄位保留、CAS、staging/backup、失敗恢復和跨資源 journal 測試 |
| 6 前端架構 | Tauri 原始 API 僅存在於平台閘道器；設定面板和控制器按功能拆分；殼元件設有 900 行回歸上限 |
| 7 設定中心 | 遊戲 / 擴充套件 / 應用導航、可用性和能力狀態由登錄檔組合；草稿會話和 Mod 工作流有獨立控制器 |
| 8 任務執行時 | 初始化、啟動、Mod 加工和自動跟房共享任務狀態、衝突鍵、取消、時間線、錯誤碼和後端重試 |
| 9 診斷 | 結構化任務時間線、能力健康和脫敏日誌可匯出 ZIP；測試驗證路徑、帳號和憑證不會洩漏 |
| 10 資源治理 | 可選視窗按需建立並在停用時銷毀；worker、監聽器和快捷鍵由能力生命週期回收；提供 Release 基線指令碼 |
| 11 測試體系 | Rust 單元/遷移/整合測試、前端邏輯/互動/同步測試、架構契約、嚴格 Clippy 和生產建置 |
| 12 發布收口 | 發布入口從乾淨提交建置 NSIS，儲存原始碼和檢查證據；本機也可產生 MSI，補傳重用原產物 |

每次 RC 必須依次執行：

```powershell
npm run check
npm run build
cargo test --locked --manifest-path src-tauri/Cargo.toml
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets --all-features -- -D warnings
npm run build:nsis -- -- --locked
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/measure-release-baseline.ps1
```

正式發布使用 [統一發布入口](release-workflow.md)；它會在隔離原始碼快照中重新執行檢查並記錄結果。上面的工作區建置用於本機驗收，不能作為已繫結原始碼提交的正式發布任務。

## 人工實機門禁

下列行為不能由儲存庫測試或無副作用冒煙替代，必須在真實 D2R、Battle.net、帳號和
本機遊戲環境中完成。它們不是重構遺留程式碼，而是 RC 發布前的外部系統驗收：

- CN/Global、Token/Battle.net、多帳號序列啟動、停止和視窗切換；
- 自動跟房的主號、跟隨號、取消和失敗重試；
- 音訊遙測、辨識 Mod 安裝/升級、掉落與場景統計；
- 存檔目錄監聽、覆蓋層定位、多顯示器恢復和全域快捷鍵；
- 從真實舊版資料升級、失敗恢復備份，以及安裝包覆蓋升級和還原。

人工門禁失敗時不得發布；修復必須增加能夠穩定重現該缺陷的自動測試，然後重新執行
全部自動驗收。
