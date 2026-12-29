# 文件目錄

使用者從使用手冊開始，開發者從開發指南和架構說明開始。歷史記錄保留決策背景，不作為當前操作說明。

## 使用

- [使用手冊](user-guide.html)：分步上手、Mod、擴充套件功能和故障排查；與桌面應用程式共用同一離線頁面。
- [更新記錄](../CHANGELOG.md)：版本變化與歷史記錄。
- [安全政策](../SECURITY.md)：權限、本機資料、連線範圍與漏洞報告。

## 開發與維護

- [開發指南](DEVELOPMENT.md)：環境、執行、驗證和目錄歸屬。
- [架構說明](architecture.md)：當前結構、依賴邊界與維護約定。
- [貢獻指南](../CONTRIBUTING.md)：提交流程與相容要求。
- [發布指南](release-workflow.md)：唯一維護者入口，負責準備、發布與補傳。
- [雙源更新協議](dual-source-updates.md)：清單、相容、下載與事務邊界。
- [資源分發](mod-resource-distribution.md)：軟體、加工器和 Mod 的歸屬。
- [加工器內建與模組協議](processor-pairing.md)：安裝資源校驗、模組相容和重做要求。
- [音訊遙測 v7](AUDIO_TELEMETRY_V7.md)：Hub 端當前解碼協議。
- [輕量 Mod](lightweight-mod-generation.md)、[桌寵衣櫃](PET_WARDROBE.md)：領域專項說明。

## 決策與驗證記錄

- [ADR](adr/)：雙用戶端啟動上下文、模組架構和純淨模式。
- [登入就緒研究](research/d2r-token-readiness.md)與[實機驗證計劃](research/loader-readiness-test-plan.md)。
- [重構驗收記錄](REFACTOR_ACCEPTANCE.md)、[效能基線](release-performance-baseline.json)。
- [本輪審查與實施](review-2026-09-28.md)。
- [2026-09-30 審查記錄](review-20260930.md)與[跟房超時分析](room-timeout-analysis-20260930.md)。

以下是有日期或階段邊界的歷史證據，不能代替當前實現與驗證：

- [音訊遙測 v4](AUDIO_TELEMETRY_V4.md)：舊協議，當前使用 v7。
- [桌寵開發記錄](pet-progress.md)與[桌寵視覺驗收](pet-visual-review/README.md)。
- [手冊截圖來源](guide-images/README.md)：包含截圖日期、模擬狀態和更新限制。

## 文件維護約定

README 只回答產品用途、下載安裝、開始使用和開發入口。操作細節寫入手冊，版本變化寫入 `releases/` 並從更新記錄連結；架構事實寫入架構說明，決策過程寫入 ADR。不要在多個入口重複維護完整功能列表或歷史更新日誌。

`user-guide.html` 和 `stats.html` 是桌面執行資源，修改路徑必須同步 Tauri 資源清單與 Rust 讀取路徑。`guide-images/` 是手冊執行資源；其他審查圖和開發記錄不打入安裝包。`resources/` 中的 JSON 屬於版本化分發協議；v1 保留相容，新的發布使用 v2。
