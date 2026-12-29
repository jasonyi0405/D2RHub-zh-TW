# MYMOD 房間工具研究（2026-10-19）

研究物件：`C:\Diablo II Resurrected\mods\MYMOD\MYMOD.mpq`。僅靜態讀取，未執行配置器、未改寫 MYMOD、未向遊戲傳送按鍵。以下路徑相對 `data/global/ui/layouts/`。

## 一鍵崔凡克及類似入口

- `CALL/OnekeyTravincalhd.json` 是 PausePanel，透過計時器開啟 WaypointsPanelExpansion，0.1 秒後開啟 CALL/WP-t-autuexitonekey，0.3 秒後解除安裝自身。
- `CALL/WP-t-autuexitonekeyhd.json` 是 WaypointsPanel。Tabs 設定 tabCount: 3、defaultTab: 2、onSwitchTabMessage: Waypoints:SelectWaypoint；末尾計時器解除安裝輔助面板、原傳送面板和入口面板。
- 這是借用原生面板、預設選擇事件和計時器串聯動作；沒有看到尋路或連續移動指令碼。defaultTab 如何對應到當前遊戲裡的目標點、是否要求已解鎖傳送點及特定場景，必須實機驗證，不能僅憑檔名斷言可在任意地點傳送。
- 多份 HUDPanel075hd.json / HUDPanel065hd.json 中的入口處於註解狀態。檔案存在不等於當前配置啟用。CALL/WPautuexitonekeyhd.json 等有類似模板，需分別核對活動入口與配置器選擇。

## 快速退出、再次開始、加入

- `CALL/helppanelexithd.json`：PausePanel 內的計時器傳送 PausePanelMessage:ExitGame，隨後解除安裝自身。
- `QuickHellGamePanelhd.json`：隱藏到螢幕外的 MainMenuHDPanel，計時器傳送 CharacterSelect:LoadCharacter:2，然後解除安裝面板。名稱表示快速地獄遊戲，但這裡沒有自訂房名密碼欄位；不能當作按房名加入朋友房間的介面。
- `CALL/onekeyhd.json`、`CALL/HJWPautuexitonekeyhd.json` 同時請求退出面板和快速遊戲面板。計時器值 -1 是該 Mod 的實際寫法，尚未確認遊戲排程順序和載入競態；不能當成已可靠序列的跨場景狀態機。
- `CALL/mymodjoingamepanelhd.json` 和 `My1ModLobbyjoingamepanelhd.json` 使用原生 JoinGamePanel，保留房名、密碼輸入及 JoinGame:JoinGame。暫停選單和背包入口透過 PanelManager 打開面板，局內快捷加入仍依賴原生表單上下文。

## 屍體拾取按鈕為何能放到頭像旁

`mymodsShowListLayouthd.json` 根型別仍是 PartyPanel。ListContainer / FriendsListTemplate 是玩家列表及每個玩家的行模板，行內保留名為 LootBodyButton 的 ToggleButtonWidget，位置變為 x:80, y:20，訊息為 PartyPanelMessage:ToggleLootBody。同類結構還存在於 mymodsShowNamePassLayouthd.json、mymodsShowPassWordLayouthd.json 等檔案。

關鍵是保留原生 PartyPanel、玩家行上下文、控制項名稱和切換訊息，並修改外觀位置，而不是新增一個能夠任意指定玩家的權限 API。按鈕資源的 untoggled/toggled 幀分別為 0/4，還有按下、懸停、停用幀。

## 一鍵允許所有人 / 指定玩家的可行性

| 方案 | 當前證據 | 結論 |
|---|---|---|
| 在玩家行內點選按鈕 | 原生按鈕、列表繫結和切換訊息存在 | 有靜態依據；需專家角色實機確認開關方向 |
| 用 Timer 全域廣播 ToggleLootBody | 未見目標參數；訊息依賴行上下文 | 不能據此可靠實現 |
| 每一行無條件切換 | 切換不是「設定為允許」 | 可能關閉已有授權，不應上線 |
| 快捷鍵開啟列表，辨識未授權行後點選 | 可基於可見姓名、狀態和位置 | 需處理縮放、加入退出、重排、截斷姓名與已授權狀態 |
| 按名字授權某人 | 未見按名字或 ID 的訊息介面 | 需定位可見姓名對應行，不能猜固定行號 |

推薦先做唯讀診斷原型，顯示辨識到的玩家姓名和授權狀態，再驗證快捷鍵。全員授權應跳過自己及已授權行，每次點選後重新確認姓名與狀態；名單改變時停止並重讀，無法辨識時不點選。此輪未實現未經實機驗證的自動授權，也未宣稱遊戲原生支援「允許所有人」訊息。


## 設定項核驗

官方資料確認輔助功能和部分設定存在，但未提供完整 Settings.json 鍵值表：

- [Blizzard：Technical Alpha Learnings](https://news.blizzard.com/en-gb/article/23695734/technical-alpha-learnings)
- [Blizzard：Accessibility](https://news.blizzard.com/en-gb/article/23700733/how-were-making-diablo-ii-resurrectedtm-more-accessible-to-everyone)
- [Blizzard：2.4 patch notes](https://news.blizzard.com/en-us/article/23788293/diablo-ii-resurrected-patch-2-4-ladder-now-live) 明確舊畫面模擬有三種選項，當前值為 0 不能證明欄位只有 0/1。

Chat Gem Mode、Private Game Security、Combat Feedback、Graphics Mode、Legacy Graphics Mode、AutoMapFade、HDR 參數、音訊預設和歷史快取項均沒有新增編輯入口。新增 13 個含義明確的開關只在原檔案存在且為 0/1 或 true/false 時顯示，不創造不存在的配置項，不改型別，不自動重寫其他欄位。

## 多屏證據與驗證邊界

原實現將 MONITORINFOEXW.szDevice（DISPLAY1/2）直接當持久 ID，前後端均以此對應儲存佈局。重新編號可能造成槽位關聯到另一屏。新實現透過 EnumDisplayDevicesW 的 EDD_GET_DEVICE_INTERFACE_NAME 獲取裝置介面 ID；畫面標籤仍為 DISPLAYn，校準快取使用同一身份。

舊方案沒有裝置身份，遷移按完整 bounds 匹配，再按名稱，最後回退主屏；無法無損推斷舊螢幕同時換位或更換介面的歷史。新身份也不保證跨介面、驅動重灌後保持不變。前後端回歸測試覆蓋名稱交換、負座標和列舉順序變化。尚需真實雙屏拔插、主屏切換、混合 DPI 與睡眠喚醒測試，靜態風險點不等於使用者現場已重現的唯一原因。

後續調整：軟體端影像匹配和快捷鍵逐人反轉已撤銷。改為獨立 `party_loot` Mod 加工模組，在左側玩家列表逐人點選原生拾取按鈕；不提供全員廣播。
