# 開發預覽

臨時驗證日誌、加工成品和提取副本請放在根目錄 `.codex-tmp/` 中；不要作為原始碼提交。這裡保留可重用預覽和明確需要歸檔的審查材料，執行時測試所需的資源清單放在 `resources/`。

先執行 `npm run dev`，再存取以下 Vite 路徑。預覽使用演示資料，不讀取真實帳號，也不證明遊戲內操作成功。所有預覽都不在 `vite.config.ts` 的發行入口中。

| 頁面 | 用途 |
| --- | --- |
| `/visual-audit.html` | 真實設定、Mod、擴充套件與視窗元件的審查夾具；當前保留根路徑 |
| `/dev/previews/pet-settings-review.html` | 桌寵設定，`?lang=en` 英文、`?state=new` 新使用者 |
| `/dev/previews/pet-visual-review.html` | 桌寵裝扮三幀，`?slot=hands` 手部、`?new=1` 新品 |

真實元件使用 `/src/...` 的 Vite 絕對引用，移動 HTML 後不改變元件來源。不要將預覽入口加入發行建置，也不要讓演示資料進入生產程式碼。手冊截圖的來源與日期記錄在 [圖示說明](../docs/guide-images/README.md)。
