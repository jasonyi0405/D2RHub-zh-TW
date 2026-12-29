# 快捷場景模組與局內房間流程對照

核對日期：2026-10-19。加工器原始碼來自相鄰 `d2r-audio-mod`，MYMOD 來自本機遊戲 mods/MYMOD。以下是靜態程式碼核對，不代表遊戲內行為已驗證。

> 整理說明（2026-10-20）：下文 `dev/` 路徑是歷史驗證輸出位置，臨時成品、提取副本和診斷快照已清理，不作為儲存庫交付物。實現與校驗依據保留在原始碼、測試和 `resources/scene-shortcuts-*.json` 中。

## 當前使用條件

場景重開和左側玩家屍體拾取按鈕均使用遊戲原生控制項與訊息鏈，無需影像辨識或 OCR。場景重開需在 A3、崔凡克或 A4 小站處重開或創房。下文保留配方演進記錄，當前使用條件以本節為準。

## 局內建立與加入

| 環節 | 當前加工器 | MYMOD |
|---|---|---|
| 房間入口 | 從原版重建兩份高畫質暫停選單，注入鍵盤導航入口；Hub 傳送 Esc、左/右兩次、Enter | 透過背包、暫停選單或輔助面板開啟原生/自訂房間面板；不同入口不完全相同 |
| 表單隔離 | 大廳表單與 D2RHubInGameCreateGame / D2RHubInGameJoinGame 分離 | 原生面板以及 CALL/mymodcreate、CALL/mymodjoin 等自訂面板並存 |
| 局內建立 | 按鈕及輸入框 Enter 路由到 D2RHubCommitCreateGame；10 ms 開啟暫停選單，50 ms 按子節點順序排隊退出、CreateGame:CreateGame、清理 | CALL/mymodcreategamepanelhd.json 的建立按鈕和輸入框 Enter 直接傳送 CreateGame:CreateGame |
| 局內加入 | r33 按鈕及輸入框 Enter 直接傳送 JoinGame:JoinGame，不走退出控制器 | CALL/mymodjoingamepanelhd.json 的按鈕和房名/密碼 Enter 直接傳送 JoinGame:JoinGame；背包快速加入按鈕開啟 JoinGamePanel |
| 建立難度 | 加工表單追加 50 ms 的 CreateGame:SetDifficulty:2，預設地獄 | 表單提供 0/1/2 難度按鈕；快速地獄是另一條 CharacterSelect:LoadCharacter:2 鏈路 |
| 房名密碼 | Hub 提供規則、序號、預填、前台貼上/背景按鍵、帳號租約和失敗處理 | JSON 主要提供原生快取與輸入框，未見與 Hub 等價的跨帳號規則/序號系統 |
| 下一局地獄 | 獨立可選雙 Esc 模組；10 ms 開啟暫停選單，50 ms 排隊退出和 CharacterSelect:LoadCharacter:2 | QuickHellGamePanel 本身僅傳送 CharacterSelect:LoadCharacter:2；CALL/onekey 又會同時開啟退出輔助面板和快速遊戲面板 |
| 原 Mod 外觀 | 兩份高畫質暫停選單從原版重建，會覆蓋源 Mod 在這些檔案上的自訂內容；其他 HUD 內容按加工規則保留 | 多種 HUD 比例、背包及配置器變體，啟用情況取決於最終寫入的檔案 |

相同訊息不等於相同時序。當前加入已與 MYMOD 的直接提交方式一致，不應因為 MYMOD 的「退出再下一局」檔案而給加入流程重新加上退出。建立是否也能改成直接提交，需要用相同遊戲版本和場景做對照核查；此次不擅自改動現有建立鏈路。

「建立表單直接提交建立」具體指：玩家仍先開啟表單、填寫房名密碼，再點選建立按鈕或在輸入框按Enter。MYMOD 將這個按鈕/Enter事件直接連線到 CreateGame:CreateGame；加工器的局內表單將同一事件連線到輔助控制器，先安排退出再提交建立。這裡的「直接」描述按鈕事件走哪條訊息鏈，不是沒有表單、沒有按鈕或自動建立。

證據位置：加工器 `src/generator.rs` 的 room_submission_layout、patch_room_form_layout、quick_recreate_layout、install_in_game_room_tools；Hub `src-tauri/src/capabilities/room_automation_windows.rs` 的 open_room_form；MYMOD `data/global/ui/layouts/CALL/mymodcreategamepanelhd.json`、`CALL/mymodjoingamepanelhd.json`、`CALL/onekeyhd.json`、`QuickHellGamePanelhd.json`、`controller/playerinventoryexpansionlayouthd.json`。

## 快捷場景加工模組的接入方案

獨立可選功能組 `scene_shortcuts` r1 已接入加工器、Hub 單個/批次加工與成品校驗，不依賴聲紋、不強制安裝房間工具，也不預設勾選。介面名稱為「場景重開」。

1. 加工器：獨立實現檔案，CLI 功能開關，單獨 recipe/fingerprint；覆蓋 minimal、augment、已有聲紋重用三條建置路徑。
2. Hub：單獨加工選項、批次加工、已有功能繼承、輸出檔案校驗與缺失模組錯誤；舊加工器不認識新開關時明確報錯，不能假報成功。
3. 配方：記錄目標、觸發方式、原始佈局來源、產生檔案和時序；僅替換本模組命名的節點，重複加工冪等。
4. 共存：不覆蓋現有建立/加入導航；提供頂部按鈕和遊戲幫助鍵入口。明確提示替換高畫質幫助頁，原頁儲存到 `.mpq/d2rhub-scene-shortcuts-original-help.json`，不改使用者按鍵繫結。
5. 目標：必須區分崔凡克、憎恨囚牢第二層傳送點與第三層勞模本體。MYMOD 的 levels.txt 中第二層有 Waypoint=26，第三層為 255；不能把「勞模」當作存在原生第三層傳送點。
6. 驗收：普通/專家角色、城內/野外、已解鎖/未解鎖、高畫質佈局、現有房間工具和雙 Esc 共存。使用時需在 A3、崔凡克或 A4 小站處重開或創房，採用遊戲原生訊息鏈，無需影像辨識。

**使用者確認的行為**：人在崔凡克，點選或按鍵後直接 loading，下一房間落在崔凡克小站。模組重現 MYMOD 的小站選擇與重開鏈，而不是「建立後再走到指定地點」，也不提供猜測的勞模第三層索引。使用者確認的是 MYMOD 行為；新模組仍待遊戲內驗收。

## r1 實現與使用

- `d2r-audio-mod/src/generator/scene_shortcuts.rs` 獨立實現配方，CLI 使用 `--features scene-shortcuts`；可與 rooms、esc-next-game、audio 等組合。
- 從原版 CASC 讀取傳送面板，使用 MYMOD 輔助面板的 tabCount=4、defaultTab=2 和 Waypoints:SelectWaypoint 控制項事件；保留 100/200/300ms 鏈路及退出/地獄載入訊息。它們是已觀察到的 UI 事件參數，不是新猜測的地圖 ID。
- 頂部「場景重開」按鈕與遊戲當前繫結的幫助鍵進入同一鏈路；僅高畫質介面。傳統畫面、手把觸發和不同場景需要另行驗收。
- 該鏈路使用 CharacterSelect:LoadCharacter:2，不使用自動跟房的房名、密碼或遞增序號。不要把它當作多人指定房間規則的另一種觸發方式。
- 加工器會保護已有幫助頁備份，拒絕降級未來版場景模組；Hub 校驗入口、時序、傳送控制項、退出、載入、HUD 和備份檔案。
- 初次測試建議複製成品單獨選用，在可接受退出當前房間時，從已解鎖的崔凡克小站場景觸發。驗收記錄應包括遊戲版本、角色模式、起點、觸發方式和實際落點。勞模等其他地點不能僅憑崔凡克結果宣稱支援。

本機驗證已完成：獨立 scene-shortcuts 成品、從該成品增補 rooms + esc-next-game 的組合成品均可產生；幫助頁備份逐位元組保留。Hub 接受組合成品，並拒絕在臨時副本中將重開時序篡改為 0ms 的佈局。加工器單元測試、前端功能選項測試、生產建置及說明書資源檢查通過。測試輸出放在 `dev/scene-shortcuts-review/`，沒有安裝到遊戲或啟動遊戲；遊戲落點尚待實機驗收。

## 為什麼不能直接照搬「一鍵崔凡克」檔案

OnekeyTravincal 開啟傳送面板，然後開啟另一個 WaypointsPanel。後者把 TabBar 的 onSwitchTabMessage 改成 Waypoints:SelectWaypoint，defaultTab 為 2。它借用了控制項事件參數，不是一個帶地圖 ID 的顯式「傳送崔凡克」命令。部分 HUD 入口被註解，其他幫助頁變體又加入了退出重開鏈路，必須確定實際啟用變體。

## 一個按鍵點選所有當前玩家

從輸入自動化角度，一個快捷鍵可以依次點選多個玩家行。若目標只是「把每個授權按鈕點一次」，可實現宏，但第二次會把已有授權反向關閉，也可能誤點因玩家退出而移動的行。

若目標是「讓所有人都可以拾取」，需要以下流程：

- 開啟固定的 PartyPanel 佈局，獲取當前可見玩家和按鈕狀態；只處理最多七個其他玩家。
- 排除自己、停用按鈕和已經允許的玩家。
- 每次點選前確認該行仍對應同一玩家；點選後確認已切換為允許，再處理下一行。
- 名單變化、聊天/對話框遮擋、遊戲失焦或狀態不明確時停止。
- 指定某個人時按可見姓名匹配，不能用固定第幾行代表某個玩家。

MYMOD 的 LootBodyButton 位於玩家 ListItem 模板內，訊息是 PartyPanelMessage:ToggleLootBody。現有檔案沒有展示「允許所有人」或「SetLootBody=true」的介面，也沒有按角色名字作為參數的訊息。不能假定在多個按鈕上加 acceptsReturnKey 就會廣播到全部玩家。

推薦路線是固定列表佈局加按鍵觸發的狀態辨識/逐行點選。純 JSON 廣播暫缺依據；座標宏可以做，但不應包裝成可靠的「全員允許」。


## 左側玩家屍體拾取按鈕模組

已取消軟體端影像匹配與快捷鍵反轉方案。獨立 `party_loot` 模組使用原生 PartyPanel / FriendsListTemplate / LootBodyButton，訊息為 `PartyPanelMessage:ToggleLootBody`。位置沿用 MYMOD 的列表 x=81、行 y=260/height=174、按鈕 x=80/y=20。普通來源從原版 CASC 構造獨立面板；已有 MYMOD 列表則只合併按鈕並重用啟動器，保留其他玩家資訊。沒有全員廣播、自動點選或鍵盤繫結。

同名加工先在同一 mods 目錄內的暫存目錄產生與校驗，再將原目錄重新命名為 `<源名>_backup_<唯一編號>`，安裝新目錄。備份內檔案不變；原始備份可作為後續重做來源。已加工來源保留其原有來源鏈。事務日誌支援替換中斷恢復，執行中的 Mod 拒絕替換。單項和批次加工均可選擇。

### 拾取按鈕 r2：JCY 相容修復

實測回饋的 `jcy-x` 來自 `jcy`。其 HUDWarnings 在 8ms 關閉，而 r1 新面板在 1s 才打開；JCY 的 JcyPartyExtra 已有玩家行，拾取按鈕卻在 (9999,9999)。r2 優先合併已有 JCY 列表，保留 204 行距與原始內容，補齊原生按鈕材質和訊息。按鈕對齊 MYMOD 已知的首行全域座標 (161,280)，文字右移留出空間，玩家行點選寬度擴到 300。啟動定時器移到第一項立即執行，清理 r1 的重複啟動器。宿主校驗新增載入時機與 JCY 行內繫結檢查，r1 可升級到 r2，未來未知版本仍拒絕覆蓋。

當前 `jcy-x` 的直接修補僅替換 JcyPartyExtra，沿用其現有 6ms 啟動入口，保持當前已安裝 Hub 的 r1 清單相容；原檔案儲存在該 Mod 的 `d2rhub-backups/party-loot-20261019-171924/`。加工器與內建打包檔案升級為 r2。按鈕實際顯示與點選效果仍須重啟遊戲後由使用者驗收。


## 2026-10-19 r2 實測回饋修正

r1 被使用者實測為：遠離可用小站回第三幕城鎮，能看到小站時回第四幕；因此不能視為「保留當前場景」已實現。MYMOD 的 ydata/helpset/helppanelhd-WPonekey.json 註解為「小站重建回A4」，其 WPautuexitonekey 使用 tabCount=4；崔凡克專用 CALL/WP-t-autuexitonekey 使用 tabCount=3。r2 改用後者的 tabCount=3/defaultTab=2，保留現有 100/200/300ms 重開鏈。該參數是控制項參數，不能解釋為地圖編號；修正後仍需在實際可互動小站附近驗證落點，不保證任意距離或勞模場景。

JCY 的 HUDWarnings 在 8ms 關閉，r1 工具欄安排在 10ms，導致按鈕未載入。r2 將工具欄啟動器放在第一項立即執行，保留 JCY 原有關閉行為。版本和指紋同步更新，允許準確辨識的 r1 升級，拒絕未來版本降級。

已直接修補 jcy-x 的 HUD 啟動器、場景傳送面板和兩份模組清單，備份位於 d2rhub-backups/scene-r2-20261019-200450。重啟遊戲生效；軟體使用支援 r2 的新建置。未自動啟動遊戲或執行重開。


### 20:32 配置器切換「一鍵崔凡克」後的再次核對

實際改動是 HudPanelhd 等比例佈局中的 OnekeyTravincal 按鈕由註解變為啟用。其提示為「從A4城鎮不用點傳送站直接到定義傳送點」；呼叫 CALL/OnekeyTravincal → WP-t-autuexitonekey，沒有退出或建立訊息。當前 helppanelhd.json 和 helppanel.json 仍為 HelpPanel/伊森之書，HUDWarnings 自動開啟 OnekeyTravincal 的行仍被註解。因此尚未獲得使用者所指 H 一鍵重建功能的完整啟用狀態，不能把這一配置當成完整參考鏈已驗證。之前 r2 將傳送參數改為 tabCount=3 也仍是待核實的區域性修正，而非完整功能重現。讀取快照儲存在 dev/mymod-active-travincal-review，供下一次實際配置變化對照。


### 啟用「幫助快捷鍵：重建回3C或超市」後的完整差分

已獲得完整生效配置。此次變化有兩處：helppanelhd 從伊森之書變為小站重建控制器；HUDWarnings 的 1 秒 OpenPanel:CALL/OnekeyTravincal 啟動項由註解變為啟用。核心是跨進房的兩段鏈路：H → WPautuexitonekey（tabCount=4/defaultTab=2）→退出/下一局地獄；新房 HUDWarnings → OnekeyTravincal → WP-t-autuexitonekey（tabCount=3/defaultTab=2）。前段回 A4 與後段去目的地是不同用途，不能把前段的4簡單改成3代替後段。先前 r2 正是缺了新房啟動後的目的地鏈，修改前段參數不能算重現完成。此結論來自配置器套用前後的實際檔案差分；尚未實機執行加工產物。快照：dev/mymod-active-rebuild-review。


## r3：按已啟用 MYMOD 的完整兩段鏈修正

前段 H/按鈕：原生小站面板 → 100ms 選擇 tabCount=4/defaultTab=2 → 200ms 退出並重建地獄 → 300ms 清理。後段每次進房：HUD 立即開啟獨立 Entry 面板，1 秒後執行 Arrival，後者立即開啟小站面板、100ms 用 tabCount=3/defaultTab=2 選擇崔凡克、300ms 清理。Entry 在1.4秒自行解除安裝，不受 JCY 在8ms關閉 HUDWarnings 影響。傳送清理不再提前解除安裝前段重建控制器。

保持 MYMOD 的行為：每次進房都會嘗試傳送，並非只在按 H 重建後執行，也不是保留任意當前地圖。只有崔凡克參考鏈；實際遊戲落點仍待使用者測試。安裝時去除源 MYMOD 的同用途 OnekeyTravincal HUD 啟動項，避免重複執行。r1/r2 精確指紋可升級至 r3，未來版本拒絕降級。Hub 校驗兩套傳送參數、獨立進房控制器及全部時序。此次不修改使用者的 jcy-x，由使用者自行加工。


## r4：僅保留幫助快捷鍵入口

刪除頂部場景重開按鈕及啟動器，升級舊版時移除本模組的舊工具欄檔案。獨立進房控制器仍在啟動後1秒啟動傳送鏈、1.4秒解除安裝自身；1.4秒是相容實現的生命週期安排，不是MYMOD參數或傳送成功確認，也不代表按H後固定等待1.4秒。r1/r2/r3可升級，實際落點仍需測試。


## 升級校驗修正

舊場景模組作為升級來源時按清單中的 r1/r2/r3 配方校驗原佈局；新產生產物仍必須滿足 r4 指紋與佈局，不能用相容校驗接納舊版為新成品。修復拾取按鈕和場景模組同時要求佔據 HUD 第一項的衝突：允許多個立即啟動項組成字首，仍拒絕延遲項之前無法到達、或 HUD 已被關閉後的啟動項。已唯讀驗證使用者 jcy-x（場景 r2 + 拾取 r2）和 r1/r2/r3/r4 樣本，並驗證新產生的場景+拾取組合產物。修改位於 Hub 校驗器，加工器保持 r4；僅替換加工器不能修復舊 Hub 的此次錯誤。


## r5：直接 HUD 觸發，移除獨立進房控制器

使用者確認：當前啟用的 MYMOD 在崔凡克或 A3 主城能看見小站的位置按 H，可以直接載入下一房間併到達崔凡克；r4 成品卻停在 A4。靜態檔案不能確定失敗發生在哪一步。r5 去掉自行新增的 SceneEntry Panel 和1.4秒解除安裝，恢復參考中的 HUDWarnings 1秒直接啟動 Arrival。JCY 的8ms HUD關閉動作延至1秒，傳送啟動放在關閉前；其餘 HUD 子項保留。這是明確的相容調整，不聲稱已實機驗證。

兩套 waypoint 控制項改用當前 MYMOD 的 WPautuexitonekey/WP-t-autuexitonekey 檔案快照，隨加工器編譯內建；僅重新命名面板/引用和清理計時器，不再從原版控制項拼裝。模板比較測試驗證非計時器欄位一致。舊r1–r4作為升級來源按原配方校驗，新產物要求r5，並拒絕舊獨立控制器、頂部按鈕或1秒前關閉HUD。使用者自行更新jcy-x，本次未修改遊戲目錄。


### r5 實機回饋仍停 A4：未解決

使用者回饋 r5 仍停在 A4，實際安裝清單確認是r5，直接傳送定時器存在。靜態檢查發現此前未覆蓋的差異：JCY在1ms開啟另一個HUDWarningsPanel（JcyHudWarnings），且主HUD透過ClosePanel關閉；有效MYMOD的副本啟動在1秒，主HUD透過UnloadPanel解除安裝。尚無遊戲執行時證據證明計時器被取消或未重新初始化，不能將上述差異直接認定為已證實根因。已請求區分冷啟動第一局和後續重開的行為，未繼續變更遊戲目錄或發布新的延時猜測修補檔。快照儲存在dev/scene-r5-failure-review。


## r6：原始鏈路檔案照搬，HUD合併單列

已取消自行產生的D2RHubScene控制器。內建當前使用者已確認可用MYMOD的10個原始檔案（幫助頁高畫質/原版、原版小站佈局、CALL目錄輔助面板及QuickHellGamePanel），原位元組寫入成品，不重新命名面板、控制項或訊息。SHA-256清單在Hub resources/scene-shortcuts-v6.json；新增校驗按此清單檢查原樣檔案。覆蓋前的源佈局儲存在d2rhub-scene-original，已有幫助頁備份保留。

HUD不能整體覆蓋，否則會引用源Mod不存在的其他功能。因此保留源HUD內容，移除舊D2RHubScene啟動器，末尾放入MYMOD原來的1秒UnloadPanel:HUDWarnings、1秒OpenPanel:CALL/OnekeyTravincal兩個計時器（順序及重複名稱保留）。JCY的OpenPanel:JcyHudWarnings由1ms改為1秒，這是相容合併，不是原檔案位元組照搬。每次進入遊戲都會嘗試傳送，實際遊戲行為尚待使用者驗證，不能從靜態比較宣稱修復成功。此次未改動jcy-x。

驗證：r1–r5來源校驗、r6新產物校驗、JCY+拾取組合、檔案篡改與HUD衝突拒絕、10個檔案與本機有效MYMOD逐位元組比較均通過。


### r6仍停A4：靜態一致不等於執行一致

使用者回饋r6仍失敗。已確認安裝r6且10個參考檔案全部逐位元組匹配當前MYMOD。唯讀提取原版CASC的objects.txt/levels.txt作對照：MYMOD小站物件關鍵欄位與原版無差異，MYMOD與jcy-x的A3主城/崔凡克/A4城鎮關卡行只見聲紋SoundEnv差異。仍未定位遊戲內失敗環節。準備了Direct（H只傳送、不重建）與HudOnly（隔離JCY其他HUD啟動項）的診斷佈局和當前檔案備份，位置dev/scene-runtime-probe；未套用到遊戲目錄，未發布新的修復配方。下一步必須透過執行結果區分HUD觸發與目的地鏈執行，不能繼續以靜態校驗宣稱修復。


## r7：補齊配置器強制聯動的 actinfo 小站對應

重新檢查MYMOD配置器的PyInstaller歸檔（僅解壓資料、未執行配置器）找到實際實現文件字串：_apply_onekey_travincal_state 聯動按鈕、HUD文字、actinfo目標與「四幕傳送點修改」；一鍵崔凡克強制勾選該修改，先複製參考actinfo再修改第5行M列（act4/waypoint4）為Act 3 - Travincal。先前r1–r6只關注UI呼叫，未覆蓋該依賴，是明確遺漏。

實際比較：MYMOD act3 的waypoint2/3為Act 4 - Town/Act 3 - Travincal，jcy-x對應仍是Act 3 - Jungle 1/Act 3 - Jungle 2；act4若干額外槽位也不同。jcy-x雖已有act4/waypoint4=Travincal，單這一格並不代表完整參考列表相同。r7按當前可用MYMOD同步act3/act4全部9個waypoint欄位，保留其他幕、其他列及原始檔換行風格；保留覆蓋前actinfo備份。

原版CASC與MYMOD的小站objects關鍵欄位一致；MYMOD與jcy-x的levels逐欄位比較只見聲紋SoundEnv差異，因此本次不覆蓋objects或levels。10個UI原始檔案與r6相同，HUD接入也不新增延時猜測。Hub r7校驗增加actinfo對應檢查，舊版來源仍按舊配方接受。規則篡改測試必須能拒絕恢復為舊第三幕對應的產物。靜態修正補齊了真實配置依賴，最終遊戲落點仍待實測。
