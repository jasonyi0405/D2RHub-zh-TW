# 資源與產物歸屬

本目錄儲存分發協議需要的小型清單。加工器隨 Hub 安裝包發布；Mod 成品獨立下載，準備與發布統一使用 [發布工作流](../docs/release-workflow.md)。

| 內容 | 來源與維護者 | Git / 打包邊界 |
| --- | --- | --- |
| `mod-resources-v2.json` | 本專案的資源目錄與相容宣告 | 跟蹤；新用戶端的內建基線，遠端更新經校驗後使用 |
| `mod-resources-v1.json` | 舊用戶端的歷史資源目錄 | 跟蹤並凍結語義；不由新工作流改寫 |
| `scene-shortcuts-v6.json`、`scene-shortcuts-v7-actinfo.json` | 快捷場景配方的佈局摘要與小站對應基線 | 跟蹤；Rust 校驗器透過 `include_str!` 編譯嵌入，不能作為臨時輸出清理 |
| `vision-resources-v1.json` | 視覺辨識模型與執行庫的版本、下載地址和摘要 | 跟蹤；編譯嵌入作為資源下載的固定回退清單，模型和 DLL 本體不入庫 |
| `jcy-inventory-v1.json` | JCY 背包與倉庫預設的大小、摘要和雙端下載地址 | 跟蹤；加工需要時下載到應用程式資料目錄的 `resources/jcy-inventory`，預設本體不進入原始碼或安裝包 |
| `area-name-aliases.json` | 從使用者提供的瓜哥計時器 5.29 `levels-ch.json`、`levels-chtw.json`、`levels-mdk.json` 提取 zhCN / zhTW / zhTWO 地圖名稱及入場提示譯名，保留原始檔 SHA-256 | 跟蹤；由 `scripts/generate-area-name-aliases.py <原 resources 目錄>` 重建，Rust 編譯嵌入；按原始 Key 關聯，去掉顏色碼、任務橫幅與數字等級標註，不推測近似譯名 |
| `public/logo.png`、根 `logo.png` | 專案作者提供的同一 Logo | 跟蹤；`public/` 進入前端建置，根檔案保留相容引用 |
| `public/bongo-cat-*.svg` | 專案作者原創檔案，形象靈感另有宣告 | 跟蹤；執行時資源 |
| `public/token-copy-guide.png`、贊助圖片與 JSON | 專案作者提供 | 跟蹤；執行時資源 |
| `src-tauri/icons/` | 應用程式圖示的各尺寸產物 | 跟蹤；安裝器與應用資源 |
| `docs/user-guide.html`、`docs/stats.html` | 本專案維護的離線頁面 | 跟蹤；由 Tauri 資源清單顯式打包 |
| `docs/guide-images/` | 真實元件、模擬狀態的手冊圖示 | 跟蹤；只打包手冊實際引用的檔案 |
| `docs/pet-visual-review/` 等審查圖 | 有日期的開發驗證證據 | 跟蹤；不進入安裝包 |
| `dev/previews/` | 演示夾具與歷史設計稿 | 跟蹤；只在 Vite 開發時使用 |
| `src-tauri/gen/schemas/` | Tauri 產生的 IPC / 權限描述 | 當前跟蹤；隨 API 改動核對，不手工維護 |
| `dist/`、`target/`、`artifacts/` | 編譯、打包與發布任務 | 忽略；不進入原始碼提交 |
| Mod ZIP、含加工器的 Hub 安裝器 | 獨立原始碼建置或已確認成品目錄 | Release 附件；只在驗證後對外提供 |

素材授權見 [第三方聲明](../THIRD_PARTY_NOTICES.md)。這份表記錄出處，不替代上游授權條款。加工器的原始碼、協議、授權與建置說明由 [d2r-audio-mod](https://github.com/gjy991229/d2r-audio-mod) 維護。

安裝器透過 `src-tauri/tauri.conf.json` 顯式宣告離線文件資源；`npm run check:guide` 驗證路由、圖片引用、當前版本和打包清單。新增圖片時更新來源說明與打包宣告；不要把整個 docs 或開發預覽目錄複製到安裝器。

分發清單儲存相容範圍、版本、大小和 SHA-256；本機絕對路徑、帳號資料、發布憑證與產生目錄不屬於清單。維護工具在 Git 外儲存源路徑與發布任務；任務記錄保留精確來源提交與位元組摘要，便於複查和補傳。

圖示尺寸檔案由主圖產生後提交。需要更新圖示時使用專案已安裝的 Tauri CLI：`npm run tauri icon -- public/logo.png`，複核各尺寸透明度與外觀後再提交。舊 `create-icon.js/.cjs` 是早期佔位指令碼，會將 ICO 位元組寫成 PNG，已移除；不要用其歷史版本重建正式圖示。
