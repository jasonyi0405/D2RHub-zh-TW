# 輕量 Mod 成品

LiteHub、BoHub、NullHub 直接製作、驗證並發布成品。使用者從「設定 → Mod 管理 → 下載與更新」安裝，發布流程見 [資源分發方案](mod-resource-distribution.md)。獨立加工器和 Hub 均不再提供這三個 Mod 的產生入口。

| 成品 | 相容清單方案 | 預設啟動參數 |
| --- | --- | --- |
| LiteHub | main | `-mod LiteHub -txt -assettestmode 1` |
| BoHub | filler | `-mod BoHub -txt -assettestmode 1` |
| NullHub | min | `-mod NullHub -txt -assettestmode 1` |

以上是成品清單裡記錄的參數，用來核對成品。Mod 庫給出的預設參數只有國服會加 `-assettestmode 1`，國際服和 Steam 是 `-mod 名稱 -txt`。

現有成品中的 `generation-manifest.json` 繼續用於身份、資料版本和啟動參數相容校驗；保留該格式不意味著仍支援現場產生。Mod 列表按清單辨識方案，不根據名稱猜測。成品可繼續加工聲紋、房間工具、雙擊 Esc 下一局和死亡退房功能。

發布時使用 `.\release.ps1 -Target mods` 打包已確認的三個成品目錄；加工器獨立建置、發布。修改成品不需要更新或維護產生配方。

驗證：`npm test`、`cargo test --manifest-path src-tauri/Cargo.toml lightweight_mod::tests --lib`。

加工相容性回歸：設定 `D2RHUB_MOD_PROCESSOR` 為獨立加工器 EXE，`D2RHUB_LIGHTWEIGHT_GAME_ROOT` 為遊戲目錄，`D2RHUB_MOD_PRODUCTS_ROOT` 為包含 LiteHub、BoHub、NullHub 成品的父目錄，再執行 `cargo test --manifest-path src-tauri/Cargo.toml lightweight_all_processing_combinations --lib -- --ignored --nocapture`。測試直接讀取現有成品作為來源，覆蓋三個方案各 15 種功能組合及逐步增補、重複加工，不再呼叫產生命令。結果寫入 `artifacts/lightweight-processing-<UUID>`，原成品保持不變。

矩陣通過後，將 `D2RHUB_PROCESSING_TEST_RESUME` 設定為結果目錄，執行 `cargo test --manifest-path src-tauri/Cargo.toml lightweight_processed_same_name_replacement --lib -- --ignored --nocapture`，驗證已加工成品的同名更新事務。測試不啟動遊戲或修改帳號，遊戲內效果仍需實機驗證。

房間工具加工時可設定其子選項「建立房間預設地獄」，預設開啟。關閉後，Hub 在安裝前移除局內建立表單中的 `D2RHubDefaultHell` 初始化定時器，保留手動選擇難度、建立與加入的原生流程。單個加工與批次加工使用相同選項；已有成品可以只修改此項，再校驗並更新。

選項以布林欄位 `room_tools_default_hell` 寫入加工清單，舊清單未記錄時按開啟處理。建立副本繼承來源的選擇，更新與重做保留已有選擇；批次新增房間工具時採用本批次設定，批次模組更新保留各成品自身設定。佈局校驗同時核對清單和定時器狀態，關閉狀態若殘留初始化定時器會被拒絕。
