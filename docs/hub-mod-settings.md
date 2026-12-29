# Hub Mod 設定與繼承

Mod 管理中展開成品的設定，可編輯遊戲資料版本；LiteHub、BoHub 及其加工成品還可編輯第四幕傳送頁第 4–9 項。NullHub 不提供快捷傳送。

資料版本寫入 `data/global/dataversionbuild.txt`，同時更新成品中的對應版本記錄、檔案摘要與大小。它只是遊戲資料版本標記，不會轉換資料表，也不能證明已適配新的遊戲修補檔。

儲存前需要關閉遊戲。編輯具有修改衝突檢查、Mod 操作互斥和中斷恢復。修改後的成品仍屬於本機自訂內容，資源更新不會直接覆蓋這些改動。

## 加工成品

- 新加工、同名升級會記錄經過驗證的 Hub 來源，不依賴輸出目錄仍叫 LiteHub 或 BoHub。
- 舊 beta18 加工成品可透過加工憑證及同目錄安裝的原始 Hub 成品恢復來源；只匹配名稱不能獲得編輯權限。缺少可驗證來源時不開放設定。
- 快捷傳送只修改目標加工成品，保留其他幕與第四幕原有前三項，不改源 Mod。
- 聲紋辨識、局內房間工具、雙擊 Esc、死亡退房依舊按實際加工功能組和檔案驗證啟用。Hub 來源不會自動賦予未加工的功能。
- 普通第三方 Mod、自訂啟動預設及尚未解壓的 MPQ 不提供這兩個編輯入口。

## 驗證

`hub_mod_settings` 單元測試覆蓋基礎身份、衍生繼承、非法版本、舊頁面寫入、中斷恢復及第三方目錄拒絕。真實加工用例 `real_beta18_descendants_keep_settings_and_processing_credentials` 使用 `D2RHUB_SETTINGS_GAME` 和 `D2RHUB_SETTINGS_PROCESSOR`，僅在臨時目錄產生三個加工成品，驗證版本編輯、快捷傳送及加工憑證保留；不修改原遊戲 Mod。

瀏覽器預覽：`/visual-audit.html?surface=settings&settingsTab=mod-processing&hubSettings=1&batch=1`，資料全部為演示夾具。
