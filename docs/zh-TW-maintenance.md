# D2RHub 最新版整合與完整繁中化維護

文件更新日期為 2026-12-31。下次開新工作可直接使用[完整整合提示詞](zh-TW-task-prompt.md)，包含全案盤點、動態加工訊息、TZ 原生逐項驗收及六組方案要求。執行時重新查詢官方最新正式版並固定完整 SHA。

目前的版本以作者的 **1.1.0** 為底，修訂標示見 `src/localization/buildInfo.json` 的 `revision`。Hub 與加工器各是一個 git 儲存庫，客製內容都在分支 `zh-TW`，兩邊放在同一層資料夾，名稱是 `hub` 和 `processor`。r17 以前的 0.9.125 版留在 `D:\D2rHub-main` 與舊的封存裡，不再修改。

## 下次使用的提示詞

複製以下內容給 AI；完整要求以所指的任務文件全文為準，不必自行填入新版版本號或加工器 SHA。

```text
請先讀取 C:\我的雲端硬碟\[AI Agent]\專案移植前導\00_開始使用.md，依入口閱讀適用規則，再完整讀取本儲存庫的 docs\zh-TW-task-prompt.md 與 docs\zh-TW-maintenance.md，依全文實際完成本次工作。

請重新取得官方最新正式版並固定來源，將本儲存庫 zh-TW 分支的既有客製整合到該版，完成全部可達介面的繁體中文化、逐項驗收與 Windows x64 NSIS 安裝包。先依新版實際路由、設定登錄及獨立視窗建立完整清單，補齊新增頁面、設定中心所有子頁、唯讀欄位與提示、Mod 下載／加工執行中的詳細訊息和背景時間線，特別逐項驗收畫在遊戲上的文字（TZ 追蹤條、技能倒數、浮動按鈕）與三語切換。

保留常用方案星號及啟動方案快捷鍵各 6 組、Mod 切換不卡死、雙擊 Esc 預設只退回大廳（可選直接開新房）、敵對一律只退回大廳、可選保留原 Mod 暫停選單、開新房浮動按鈕、符文之語追蹤器，以及原始資料與更新保護。加工器依當次 Hub CI 指定提交整合。用最終安裝版實際操作驗收，分開列原碼、回歸、建置、安裝、原生 GUI 與真實遊戲結果；有漏譯或未驗項就明列，不以測試數量宣稱完整繁中化。持續完成可完成工作，交付安裝包、來源、SHA-256、驗收表與封存連結，並更新這兩份文件。
```

## 2026-12-31 v1.1.0／zh-TW-r27

- **合併 1.1.0**：來源是 Hub `26e00bed65772d1e55e94913f0b39cab14c44f9c`、加工器 `5545c8513273570561b9c189a99283a14cc4a16a`（作者 CI 指定的 commit）。作者只改一件事：五種導航模式加工時都換回遊戲原版的單位圖示。
- **單位圖示改成和作者一樣，不再用 r22 的規則。** r22 起只看圖集的尺寸，尺寸相同就保留 Mod 的。這不夠：D2RNav 的 `docs/principles.md` 寫明定位時會看玩家圖示內部的顏色和輪廓，`tools/pixel/ui/geometry.hlsl` 也只認原版圖示的裁切比例（34/36、15/18），所以尺寸相同但畫法不同的圖示一樣可能讓導航或怪物標記消失。這是照原始碼和文件判斷的，沒有在遊戲中確認。
- **做法和作者不同，結果一樣**：作者從遊戲讀出原版圖示寫進成品；這裡是移除成品裡的 `units.sprite` 和 `units.lowend.sprite`，遊戲就會用自己的，也不會因為讀不到原版檔案而失敗。導航包自帶的那兩張仍然不複製。只有 Mod 的圖示真的和原版不同時，才在加工結果註明「小地圖單位圖示已換回原版」。
- `composition.rs` 保留這裡的 `handled`，沒有採用作者「略過整個 automap 資料夾」的寫法：導航包在那個資料夾裡只有這兩張圖，結果相同。
- 用 r22 到 r26 加工過、圖示尺寸剛好相同的成品，要重新加工才會換掉。沒有改 `recipe_version`（作者也沒有改），所以 Mod 管理不會主動提示。
- **測試用的本機伺服器改成等對方讀完才斷線**（`downloads.rs` 的 `hang_up`，`vision/resources.rs` 也用）。原本送完資料就關閉，這台電腦上對方常常還沒讀到就收到連線重設，`downloads::tests` 和 `vision::resources::tests` 因此時好時壞，r12 起就有記錄。同一組測試修正前連跑 6 輪全失敗，修正後連跑 12 輪全過。只關閉寫入端（`shutdown`）不夠，10 輪仍有 7 輪失敗。是哪個軟體或設定造成重設沒有查出來。程式本身沒有改。
- 驗證：前端 105 檔、765 項通過，`npm run check`、格式和嚴格 Clippy 通過；Rust 全套 1069 通過、0 失敗、46 略過；加工器 85 通過、0 失敗、8 略過。導航效果沒有在遊戲中確認。
- 安裝檔 `D2RHub_1.1.0_zh-TW-r27_x64-setup.exe`，17902579 bytes，未簽章，SHA-256 `72722D96F4226BFC4C5177FD5776DC66DF538A4A78C7CF45095BAAE3ED308EF4`，編自 Hub `73e7ce6`、加工器 `1326090`。沒有在這台電腦安裝。

## 2026-12-30 v1.0.9／zh-TW-r26

使用者的朋友回報：先從 Steam 主程式開了 D2R，之後不管用什麼方式都開不了第二個，Hub 的執行日誌是「原遊戲程序已退出或無法確認存活，已停止啟動佇列」；戰網主程式先開也一樣。加工器沒有改，和 r25 是同一個 commit。

- **原因**：D2R 啟動時會建立名稱含 `DiabloII Check For Other Instances` 的事件，後開的 D2R 看到它就自己結束。`spawn_mutex_removal` 只對 Hub 自己開的那個程序關掉事件，從別處開的遊戲沒有人處理。
- **修法**：`launch/login.rs` 的 `release_running_games`，在送出啟動命令之前，對所有 `D2R.exe` 找出並關掉這個事件，確認已經不在。Token、Steam、戰網三個啟動點都有；戰網每 5 秒重送一次命令，每次都會再檢查。解除失敗只提醒，不停止啟動，因為掃描可能遇到剛好關閉的控制代碼。
- **沒有做背景監看**：兩個都不經過 Hub 開時，Hub 不介入，仍然會被遊戲擋下。
- **Steam 的啟動選項**：使用者實測 Steam 的 `-mod yte`、`-address us…` 會蓋過 Hub 的 miniS 和亞服。`infrastructure/steam.rs` 讀 `userdata/<帳號>/config/localconfig.vdf`，`-mod`、`-address` 的值不同，或只有 Steam 有 `-txt` 時提醒。只讀不寫：Steam 執行中改這個檔案會被它蓋回去。Steam 不一定立刻存檔，所以剛改完可能還看到舊的提醒。
- **更新檢查改看自己的 Release**：`src-tauri/src/edition_update.rs` 讀 `jasonyi0405/D2RHub-zh-TW` 的 `releases/latest`，用標籤的數字和 `buildInfo.json` 的 `revision` 比較。前端的比較和記錄在 `src/utils/editionRevision.ts`，用自己的 localStorage 名稱，不和作者版本混用。
  - **程式內下載和安裝**：沿用作者 1.0.9 的流程和指令名稱（`software_update.rs`、`UpdateConfirmModal.tsx`），來源換成自己的 Release。下載網址由 `edition_update.rs` 用固定的儲存庫、標籤和檔名組出來，不採用 API 回傳的網址；大小和 SHA-256 取自 GitHub 附件的 `size`、`digest`，再比對安裝檔內的版本。下載和安裝分兩次點擊，安裝前鎖住檔案重新核對。作者的更新清單、`release_manifest` 和下載源切換都已移除，合併作者新版時不要帶回來；`updateProtection.ui.test.tsx` 會檢查。
  - 下載的安裝檔放在下載快取的 `installers`，檔名含修訂號和 SHA-256 前 12 碼。
  - 發佈時要遵守：標籤是 `r` 加數字、`buildInfo.json` 的 `revision` 是 `zh-TW-r` 加同一個數字、Release 設成 Latest、附上檔名是 `D2RHub_<版本>_zh-TW-r<同一個數字>_x64-setup.exe` 的安裝檔（`build.ps1` 產生的檔名就是這樣，不要改名）。少一項就不會通知。
  - r25 以前的版本看的是作者的清單，不會收到 r26 的通知，要請使用者手動裝一次。
- **第一次開啟的語言跟著安裝程式**：安裝程式本來就會把選的語言寫進 `HKCU\Software\d2rhub\D2RHub` 的 `Installer Language`（1028 繁中、2052 簡中、1033 英文），但 Hub 沒有讀，新設定一律是 `zh-CN`。現在 `infrastructure/installer_language.rs` 會讀，`GlobalConfigRepository::load` 在完全沒有設定檔時套用；查不到就用繁中，和安裝程式的預選一致。不能用 `first_run_complete` 判斷，載入舊設定檔時可能會把它改回 false，那樣會蓋掉使用者選過的語言。`GlobalConfig::default()` 和舊設定檔缺欄位時仍是 `zh-CN`，和作者相同。
- **內附資源清單的版本上限**：作者的 1.0.9 忘了把 `resources/mod-resources-v2.json` 的 `hub_max_exclusive` 從 1.0.9 改成 1.0.10，`packaged_catalog_is_complete_and_trusted` 因此失敗；r25 沒有重跑 Rust 測試，所以當時沒發現。執行時不檢查這個欄位，不影響使用。以後合併作者的新版時，就算只改版本號也要跑 Rust 全套。
- 測試用另一個程序真的持有同類事件，確認解除後別的程序找不到、原程序繼續執行。**真的 D2R 和 Steam 還沒確認**。
- 驗證：前端 105 檔、765 項通過，`npm run check`、格式和嚴格 Clippy 通過。Rust 全套 1067 通過、2 失敗、46 略過，失敗的是 `downloads::tests::missing_primary_switches_once` 和 `vision::resources::tests::corrupt_mirror_falls_back_and_valid_cache_needs_no_network`，都是連測試自己開的本機伺服器被拒絕或重設。單獨連跑 6 輪，前 3 輪仍有本機連線的項目失敗，後 3 輪全過；其中 `test_server_waits_for_delayed_and_fragmented_headers` 完全不經過 Hub 的程式也會失敗，所以是這台電腦的本機連線問題，r12 時就有記錄。另外用真的 r25 Release 測過下載和核對。
- 安裝檔 `D2RHub_1.0.9_zh-TW-r26_x64-setup.exe`，17915695 bytes，未簽章，SHA-256 `8375737BF9BA16563875F0AFD91BEB7D225790A865CA72B8FA297374F68DE6A7`，編自標籤 `r26`。以 Hub 的啟動方式開啟過，語言選單預選「中文(繁體)」，取消後結束；沒有在這台電腦安裝。

## 2026-12-29 v1.0.9／zh-TW-r25

除了合併作者的 1.0.9，只改文字，功能和 r24 相同。

- **合併 1.0.9**：來源是 Hub `03cc53fe7411f0e85400e20ded32ad4fe4a6f3f8`、加工器 `fef376dc09df25c39b7d1fbd0eb40093eb2fc371`（作者 CI 指定的 commit）。作者只改一件事：小地圖和步行模式一律用導航包裡的原版單位圖示蓋掉 Mod 的，避免圖集尺寸或布局改變後導航不顯示。
- **單位圖示仍照 r22 的規則**：圖集的寬、高、每格寬度或格數和原版不同，就換回原版圖示；相同才保留 Mod 的。當時認為作者要避免的情況已經包含在內，而且五種導航模式都適用（r27 已改成和作者一樣，見最上面），所以 `composition.rs`、`nav_resource.rs` 的測試和手冊那一段都保留這裡的寫法。以後如果遇到尺寸相同但導航仍不顯示的 Mod，再改成和作者一樣。

- 修正繁體介面的轉換錯字，例如「切換隻改變」「資原始檔」「許可權」「分割槽」，清單在 `taiwanTerms.ts`，測試在 `localization.ui.test.tsx`。
- 大陸用語再換掉一批：全屏、主屏、副屏、自定義、拖動、回退、彈窗，以及當「透過」用的「通過」。檢查「通過」的句子不變。
- 內附的手冊改正 TZ 追蹤條的預設值：預設開啟。
- 兩個儲存庫的說明文件全部改成繁體，並從這一版起公開。技能圖示和野蠻人吼聲是 Blizzard 的素材，寫在 `THIRD_PARTY_NOTICES.md`。

## 2026-12-29 v1.0.8／zh-TW-r24

使用者回報技能倒數的面板切換幾次後消失、不會再出現。遊戲電腦的記錄還沒拿到，下面是讀程式找到的可能原因，**還沒在遊戲中確認是哪一個**。

- **離開遊戲的誤判與漏判**（`skill_timer/leave.rs`）：以前任何一條超過 5 秒的 443 連線結束，就當成離開遊戲並清掉倒數。現在這樣判斷：
  - 已知的服務不算遊戲。清單在 `SERVICES`，四個公開的 D2R 工具（`nocawy/D2R-IP-logger`、`joffreybesos/DcloneIPview`、`VideoGameRoulette/D2RTools`、`DiabloCloneORG/D2R_CLONEHUNTER`）用來找遊戲伺服器時，排除的是同一批位址或其中一部分：兩個一直開著的服務，和歐、亞、美的大廳。
  - 遊戲連線結束，又沒有其他不認得的長連線，就是離開，立刻清除。
  - 還有不認得的長連線時分不出哪條是遊戲，先保留。3 分鐘內連到不同位址的新連線、而且滿 5 秒，就是下一局：清掉那條連線建立以前的倒數，新的一局裡放的保留。從上一局留到這一局的連線記為服務，之後離開時就能立刻判斷。
  - 查連線的系統呼叫（`GetExtendedTcpTable`）失敗時，以前會當成全部斷線，現在跳過那一次。
  - 剩下的風險：第一次離開後停在大廳，倒數會留到進下一局；大廳停超過 3 分鐘再進場，或下一局剛好同一台伺服器，那次不會清。用本機代理的加速器會讓連線變成本機位址，完全判斷不了，要按清除快捷鍵。
  - 位址只在 `leave.rs` 裡比對，型別 `Address` 印不出來，避免寫進記錄檔。
- **面板被遊戲視窗蓋住**（`game_overlay/window.rs` 的 `Layer::keep_above`）：遊戲視窗被設成最上層時，切過去就會蓋住面板，以前不會再提上來。現在每 0.5 秒檢查一次，技能倒數、中央倒數和 TZ 追蹤條都有。
- **同一個技能只算最後一次**（`skill_timer/timers.rs` 的 `start`、`cast_as`）：主號自己的配置有戰鬥命令、蠻子又放一次時，以前會有兩個圖示，因為倒數是用配置裡的項目分辨。現在用遊戲的技能編號，後放的取代先放的，顯示在主號自己的圖示上；秒數、閃爍和提醒音用後放那一方的設定。只看先後，不比等級。同一個帳號在自己配置裡放兩個相同技能時不受影響。
- 記錄檔可以分辨原因（記錄檔裡是簡體字，先用 `[SkillTimer]` 找到那幾行）：「有遊戲視窗離開了遊戲（連線 N 秒）」後面接「清除 N 個倒數」是第一種；「其他連線結束（N 秒），保留倒數」是分不出來、先保留的情況；後面接「有遊戲視窗進入了下一局」就是靠下一局判斷出來的。只記秒數，不記位址和帳號。
- **帳號的介面語言和配音語言**：建立精靈一直寫著之後可以修改，但設定裡從來沒有入口。現在在「帳號與執行個體 → 啟動」，和其他欄位一起儲存。只有 Token 帳號會用到；戰網和 Steam 帳號的語言由各自的客戶端決定，所以不顯示。存檔用原有的 `update_account_meta`，其他欄位傳 null 不變。

### 合併作者 1.0.7 和 1.0.8

來源是 Hub `4e3a9f3151a93916c3267679b22501e9c0d932d2`、加工器 `2d3fb7853cb24c5f4e5f0203283f4caa20815ea1`（作者 CI 指定的 commit）。

- **1.0.7** 只補上 `validate_map_output` 的修正，這裡 r22 已經改過，結果相同。
- **步行導航（MapWalk）**：導航模式多了「小地圖 · 步行」，內建的導航包清單從 4.2.0 換成 4.5.1。D2RNav 的 `docs/walking.md` 寫明 Map 和 MapWalk 的檔案清單相同，只有 `cs_light_bin_c.bin` 和 `ps_ui_p.bin` 內容不同，這兩個檔案本來就在逐項核對的清單裡，所以核對規則不用改。這是照文件判斷的，沒有下載官方包實測。
- **單位圖示仍照 r22 的規則**，沒有採用作者「Mod 有就一律保留、沒有才補」的做法。尺寸不合的圖示留著，導航會不顯示；導航包裡的圖示就是遊戲原版的，補不補結果一樣。
- **自己的 D2RNav 資料夾**：沒有疊加層的匯出可以選「小地圖」或「小地圖 · 步行」。兩者的檔案清單一樣，分不出來，和全螢幕／頭頂／腳下一樣由使用者選，只用來標示。
- 贊助名單照作者更新。

## 2026-12-29 zh-TW-r23

技能倒數可以同步到其他帳號（同一台電腦多開）。作者的版本仍是 1.0.6，加工器沒有改，和 r22 是同一個 commit。

- 每個技能多一個欄位 `also`（帳號清單，`main` 是主帳號），舊的設定檔沒有這個欄位時是空的。施放的帳號按下快捷鍵時，這些帳號也開始同一個倒數。
- **只知道有按鍵**，不知道對方是不是真的有效果，也不看兩個帳號在不在同一場遊戲。不讀遊戲記憶體。
- 收到的倒數（`Run::received`）綁在收到的那個遊戲程序：它離開遊戲就清掉，施放的人離開不影響。收到的人切換配置時保留，按清除鍵才清。
- 收到的人自己的配置沒有那個技能時，圖示只在倒數期間出現，排在面板會移動的那一側，自己的圖示不會跟著動；不顯示快捷鍵文字。沒有配置可用的帳號也會顯示，位置用共用的。
- 選了「目標視窗」時，其他視窗按鍵仍會送出（`Timers::press_unseen`），只是自己不開始倒數。
- 只送給由 D2RHub 啟動的帳號，因為要知道遊戲程序是誰的。關掉「每個帳號分開」時不送，大家本來就看同一組倒數。
- 同一次施放讓幾個帳號同時開始閃爍時，提醒音只播一次。

## 2026-12-29 v1.0.6／zh-TW-r22

作者的 1.0.6 只有一項修正：小地圖導航不再移除第三方 Mod 的單位圖示。來源是 Hub `df73354f2f1616756a368e9fbf1205b81612e266`、加工器 `a08a3f152136f7ebbccee94174a5817f10f7fa38`。作者的 CI 仍指向舊的加工器 commit，這次是照發佈說明和時間對出來的。

- **沒有照作者的做法全部保留。** D2RNav 到 4.5.1 為止，著色器只認 560×36 和 288×18 的單位圖集（`tools/pixel/ui/overlay.hlsl`），尺寸不同時導航不會畫出來，它的 README 也要求手動合併時換回原版圖示。所以四種模式都照同一條規則：尺寸相容就保留 Mod 的圖示，不相容才移除並在加工結果註明。規則在加工器的 `navigation_layer.rs`。
- **作者 1.0.6 的 Hub 沒有一起改。** `validate_map_output` 仍會拒絕含有單位圖示的小地圖成品，照原樣合併會讓小地圖加工失敗。這裡已拿掉那兩項檢查。作者之後補上時，合併時對照這一段。
- 4.3.0 起的小地圖包自帶兩張原版圖示。加工時不複製它們，免得蓋掉 Mod 的。
- D2RNav 4.5.1 共用的 147 個檔案（資料表、地磚、場景）和 4.2.0 的雜湊完全相同，r20 的逐項核對不用改。4.5.0 新增的步行小地圖（MapWalk）官方包還不能在 Hub 裡選。
- **依介面語言決定預設版區**（`src/utils/defaultEdition.ts`）：簡中先國服，繁中和英文先國際服，再看有沒有設定那個版區的路徑。用在 Mod 管理的分頁、新增帳號的區服、本機識別目標。手動切換的分頁在設定視窗開著時保留，關掉再開或改語言就回到預設。首次設定精靈和路徑頁的順序沒有改。

## 2026-12-28 v1.0.5／zh-TW-r18 到 r21

四個階段各有一個標籤，在遊戲裡發現問題時可以用標籤找出是哪個階段造成的。標籤不要移動。

| 標籤 | 內容 |
| --- | --- |
| `r18` | 合併作者 1.0.5，保留全部客製功能。加工器改成自己的 `zh-TW` 分支 |
| `r19` | TZ 追蹤條，移除舊的 TZ 播報視窗 |
| `r20` | D2RNav 加工改成逐項核對遊戲原版檔案，可以使用自己的 D2RNav 資料夾 |
| `r21` | 技能倒數。安裝檔由這個 commit 編出 |

- 安裝檔的大小、SHA-256、來源 commit 與測試結果記在封存的 `build-manifest.json`：`E:\ClaudeTemp\ProjectArchives\20261228_D2RHub_1.0.5四階段整合`。同一資料夾的 `交接總結.md` 有完整經過。
- 這台電腦沒有 D2R。畫在遊戲上的功能都只用假的遊戲視窗測過，實際效果**未在遊戲中確認**。

### 畫在遊戲上的面板

TZ 追蹤條（`capabilities/tz_bar`）和技能倒數（`capabilities/skill_timer`）共用 `capabilities/game_overlay`：找遊戲視窗、分層視窗、移動與鎖定、文字繪製。改共用的部分時，兩邊的測試都要跑，`skill_timer::window_tests`、`tz_bar::window_tests` 和浮動按鈕的測試要放在同一個程序裡跑，分開同時跑會互相遮住假視窗。

- 兩條硬性條件：滑鼠要能完全穿過去，任何時候都不能搶走遊戲的焦點，也不攔截按鍵。
- 鍵盤與滑鼠掛鉤只有一組（`input_listener/runtime.rs`），桌寵和技能倒數共用。掛鉤裡只把按鍵丟進佇列，不做別的事。
- 按了什麼鍵不能出現在記錄檔或錯誤訊息裡，只記錄哪個技能開始倒數。
- 設定檔是 `modules/tz-bar/config.json` 和 `modules/skill-timer/config.json`，存的是代碼，不是顯示文字。`global_config.json` 裡的 `skill_timers` 和 `terror_zone_display` 是別的版本留下的，不讀也不改。
- 技能、職業、分類、說明和提醒音的名稱都在 `src/features/skillTimer/assets/catalog.json`，三種語言各有一欄，不經過簡繁轉換。前後端用同一份。
- 按鍵名稱有兩份：`skill_timer/keys.rs` 和 `src/features/skillTimer/keys.ts`，測試會比對。
- 會用到真的鍵盤滑鼠的測試標成 `#[ignore]`，名稱裡有 `live`，跑的時候不要碰電腦。

### 自己的 D2RNav 資料夾

選「D2RNav 自訂」時，先把資料夾複製到暫存區再檢查，原本的資料夾不會被改動。來源記在 `modules/d2rnav`，重做時會重新複製一次；資料夾不見就停止，內容變了會提醒。加工器逐項核對導航包依據的遊戲原版檔案，不再比對遊戲版本號。

## 2026-12-24 v0.9.125／zh-TW-r17

- 跟房：上游從 2026-09 起會記住「已輸入過密碼」，同一組密碼從第二間房起不再輸入，等於假設遊戲表單會留著密碼。現在主號與小號每次都重新輸入。使用者回報小號出現「遊戲名稱與密碼不相符」，這是最可能的原因，但**未在遊戲中確認**：模擬表單是設定成每次開啟都清空，才重現出空白密碼。與浮動按鈕無關，它沒有改到這段程式。
- 判斷方法：看遊戲電腦的 D2RHub 記錄，失敗那次小號（`role=follower`）若沒有 `step=password.paste`，就是這個原因；若有，要另外查。
- 追蹤器：選取的符文改用紅框、補上武器種類按鈕、「想做」、手上符文（現在能做／還差哪些）、屬性搜尋、排序、所有帳號合計，以及自畫的圓角視窗。
- 帳號卡「配置異常」按鈕的殘留簡體已修。
- 來源 `c170bcc46f52a757d7b912ff54804629ad661943`，加工器原碼樹與 r16 相同。正式 x64 NSIS `D2RHub_0.9.125_zh-TW-r17_x64-setup.exe`，11610640 bytes，未簽章，SHA-256 `F71A59A4650219710DA1DA36F4B7E92813D2F618BBD0C418BD16EC31D1AE3C23`。封存 `E:\ClaudeTemp\ProjectArchives\20261224_D2RHub_r17打包\r17-build`。
- 驗證：以同一快照跑完整建置入口，全部結束碼 0。介面測試 563 項、Hub Rust 測試 836 項（30 項預設略過）、加工器測試 61 項通過。正式版執行檔以隔離資料開啟：讀取 r16 舊存檔、手上符文、想做、現在能做、最大化／還原／最小化／關閉皆正常，「關於」顯示 r17。未驗：安裝檔沒有實際安裝、遊戲內任何行為、多螢幕、非 100% 縮放、工作列固定顯示時的最大化。
- 建置注意：可以把上一版的 `build\target` 複製過來節省時間（鎖定檔相同時），但要先用 `cargo clean -p` 清掉 `d2rhub` 與所有 `tauri*` 套件（除錯與 `--release` 各一次），它們的輸出記著舊路徑。加工器的 `processor-target` 不能複製，CMake 快取綁定原路徑，會在 `processor-clippy` 停下。

## 2026-12-24 v0.9.125／zh-TW-r16

- 開新房浮動按鈕（`df548f2`）：主號遊戲畫面左上角的原生分層視窗，連按兩下等同「創建房間」熱鍵，並送進同一個佇列，檢查與錯誤處理只有一份。可拖放釘選、調整大小、恢復預設位置；在「自動跟房」設定內開啟，預設關閉。設定另存 `modules\room-automation-float-button\config.json`，調整按鈕不會重載熱鍵或中斷流程。
- 符文之語追蹤器（`e1d341d`）：選配模組，每個帳號分開記錄完成進度，含搜尋、篩選、尚需符文、匯入匯出，滑鼠移上顯示魔法屬性並標出變動數值。維護方式見下方「本分支自有模組：符文之語追蹤器」。
- 右下角提示（`4ba5304`）：多層組合的提示逐層翻成繁中；錯誤提示 10 秒後自動關閉，滑鼠停留、最小化或收進系統匣時不倒數。追蹤器視窗因此加上 `core:window:allow-is-visible` 與 `core:window:allow-is-minimized`。
- 合併時 `legacyCatalog.json` 以 `npm run sync:zh-tw` 重產、`src-tauri/gen/schemas/*` 由編譯重產，都不手動合併。
- 來源 `8f9f3a87b54b7646150731722d66e7c4c2bacabd`。加工器原碼樹與 r15 相同（`processorCustomTree` 核對通過，沿用 r15 的本機提交 `d84a87e34ff20a8c4885c34e65e1905024b4ea7b`）。正式 x64 NSIS `D2RHub_0.9.125_zh-TW-r16_x64-setup.exe`，11611237 bytes，未簽章，SHA-256 `F96D857D34E150268328F28DADA04172F9E71FEB867B3F06DBC904BF44E4E03F`。封存 `E:\ClaudeTemp\ProjectArchives\20261224_D2RHub_r16合併打包\r16-build`。
- 驗證：以同一快照跑完整建置入口，全部結束碼 0，沒有手動補包。介面測試 556 項、Hub Rust 測試 834 項通過（29 項預設略過），嚴格 Clippy、格式檢查、加工器檢查與測試通過；`downloads::tests` 這次也通過。
- 正式版執行檔以隔離資料實際開啟：追蹤器開窗、每帳號勾選存檔、屬性提示、匯出存檔視窗與匯出內容、「自動跟房」內的浮動按鈕設定、繁中錯誤提示及其自動消失皆正常。未驗：安裝檔沒有實際安裝；本機沒有 D2R，浮動按鈕在遊戲中的顯示、點擊、開房與 4K／縮放 200% 皆未在遊戲中確認。
- 已知殘留：帳號卡「配置異常」按鈕的說明文字仍有簡體「請先遷移為 Token 直啟」，r16 未處理（之後已修，見上一節）。
- 建置注意：`build.ps1` 要從 PowerShell 啟動；從 Git Bash 啟動會用到 `/usr/bin/tar`，無法處理 `E:` 路徑。沿用 r15 的 npm 快取、Python 環境與加工器原碼的啟動腳本為封存內 `work\run-build.ps1`。

## 2026-12-18 v0.9.125／zh-TW-r15

- 回饋：朋友以 miniS（散裝 Mod，約 7.5 萬檔、21 個 txt 表，`-txt` 啟動）Token 啟動時停在「按任意鍵即可開始」，手動按鍵可進入；日誌第 1～30 次按鍵皆為 `Ok(())`，60 秒逾時時 WEB_TOKEN 0/1、互斥已清除、TCP 1119 未觀測。原因是上游 `be49736` 起登入按鍵只在發現程序後第 2～22 秒發送，慢速電腦的標題畫面在按鍵停止後才出現。官方 main（`9bf9bdd`，2026-12-14）在 v0.9.125 之後只改 README，登入流程與本機 r14 相同。
- 修改：`wait_for_game_login` 改為每 500ms 持續送鍵，直到該模式的 WEB_TOKEN 變化達標或本次遊戲 PID 建立 TCP 1119，整體仍受 60 秒登入等待限制。TCP 1119 只在標題按鍵登入後出現，作為第二個停止條件，避免進角色選擇後繼續按 Enter。`post_login_keys` 回報「已送達／尚未找到遊戲視窗／視窗拒收」，日誌於第 1 次、每 10 次及狀態改變時記錄；Tauri 指令 `send_keys_to_window` 介面不變。細節見 `docs/research/d2r-token-readiness.md` 文末。
- 來源 `eb902182904cb3e5d48ce4eeaa31980a63aa3e4b`。加工器原碼樹與 r14 相同（`processorCustomTree` 核對通過，重建提交 `d84a87e34ff20a8c4885c34e65e1905024b4ea7b`）。正式 x64 NSIS `D2RHub_0.9.125_zh-TW-r15_x64-setup.exe`，11408275 bytes，未簽章，SHA-256 `C868E09EDAD581A880D448684E833592B297CBC1DA29D0A3127C9A546068CBF3`。封存 `E:\ClaudeTemp\ProjectArchives\20261218_D2RHub_miniS自動登入卡標題\r15-build`。
- 驗證：npm ci／build／check、加工器格式／Clippy／測試、Hub 格式與嚴格 Clippy 通過；launch 模組 39 項（含新增 2 項）通過。Hub Rust 全套 804／2（23 忽略），失敗為未修改的 `downloads::tests`（`missing_primary_switches_once`、`test_server_waits_for_delayed_and_fragmented_headers`）；單獨重跑三次仍有 1～2 項失敗，錯誤為連 `127.0.0.1` 本機 HTTP 請求失敗，屬本機網路過濾環境，與 r12～r14 相同性質。建置入口因此中止，NSIS 以同一快照手動打包（`logs/nsis-release-manual.log`）。第一次建置因 PATH 有兩個 git.exe 在 processor-clone 前中止，紀錄保留在 `r15-build-attempt1-gitpath`。本機沒有 D2R，Token／戰網／Steam 實際登入與慢速電腦情境未驗；安裝檔未實際安裝。

## 2026-12-15 v0.9.125／zh-TW-r14

- 新加工選項「保留原 Mod 的暫停選單」（預設關）。房間工具與雙擊 Esc 原本都從遊戲原版重建暫停選單，來源 Mod 自己的按鈕（如 YTE 的離開並重開）會消失；開啟後改以來源選單為底，再加入房間入口。來源選單內的定時器與 YTE 失效的 Esc 提示會移除，單擊 Esc 固定為返回遊戲。原檔存於成品 `.mpq` 的 `d2rhub-pause-original`，供後續增補使用。對已加工的 Mod 改開此選項時，會從原始源 Mod 重做。
- 新加工選項「退出後直接開新房」（預設關），附屬於「雙擊 Esc 退房」（原名「雙擊 Esc 返回大廳」）。開啟後第二次 Esc 沿用上游的重開控制器，離開後以同一角色開始下一局地獄。配方仍為 r5，以指紋 `esc-next-game-v5` 區分。勾選敵對自動退房時固定回大廳；設為開新房的 Mod 不能作為敵對自動退房的目標，執行時會拒絕。
- 兩個選項在單一與批次加工都有，記錄在成品清單並由後續更新沿用。命令列對應 `--keep-source-pause` 與 `--esc-action lobby|next-game`。
- 加工器客製分兩段：`customize-processor.py` 先套 Esc 回大廳，再套 `scripts/zh-tw/processor-pause-options.patch`。由官方基準與 r13 兩種起點重建，原碼樹相同。
- 來源 `7c7b71d94303ca97bea7e33e7ced34edb1dc5c75`，客製加工器 `bb823d8f19642d58de6b821e2ca569203d199bec`。正式 x64 NSIS `D2RHub_0.9.125_zh-TW-r14_x64-setup.exe`，11423526 bytes，未簽章，SHA-256 `581E3493E29DE7546EEA9DC815F209F798309CC1A42F1008C26327FCE8CA9BF8`。封存 `E:\ClaudeTemp\ProjectArchives\20261215_D2RHub_保留原Mod暫停選單\r14-build`。
- 驗證：npm ci／build／check（介面測試 522 項）、Hub 與加工器格式及嚴格 Clippy、加工器測試 61 項通過（8 項忽略）。Hub Rust 全套第一次 803／1，失敗為上游未修改的 `downloads::tests` 本機 TCP 換源測試；第二次 804 項全過（23 項忽略）。該組單獨重跑三次有一次失敗，屬既有間歇現象。NSIS 以同一快照手動打包（`logs/nsis-release-manual.log`）。YTE 的兩份暫停選單經加工器處理後，保留全部原按鈕（含離開並重開），並通過 Hub 的按鈕路由、Esc 綁定與雙擊 Esc 檢查。本機沒有 D2R，完整加工（需 CASC）與遊戲內行為未驗；安裝檔未實際安裝。

## 2026-12-15 v0.9.125／zh-TW-r13

- 依使用者要求，Battle.net 帳號初始化、「為帳號開啟瀏覽器」與登入網址開啟也改用 r12 的無痕視窗（`browser.rs` 的 `open_private_window`），D2RHub 不再建立或改名任何 `D2RHub-<帳號>` 瀏覽器設定檔；帳號改名的設定檔名稱同步已移除。刪除帳號仍會清掉舊版留下的設定檔。初始化步驟文案改為「無痕瀏覽器／準備無痕瀏覽器視窗」，英文與語系清單同步。
- 來源 `485041ca364da3ed0b09133039e342555648232c`。正式 x64 NSIS `D2RHub_0.9.125_zh-TW-r13_x64-setup.exe`，11387907 bytes，未簽章，SHA-256 `09DEE601F47E4DE86E0B0BCB4238E7710D8CA4A1F8960C91CF83C9D49FE1C116`。封存 `E:\ClaudeTemp\ProjectArchives\20261215_D2RHub_無痕Token與安裝繁中\r13-build`。
- 驗證：npm ci／build／check、Hub 與加工器格式及嚴格 Clippy、加工器測試通過；瀏覽器測試 5 項、帳號精靈 18 項通過。Hub Rust 全套三次都有一項上游未修改的環境敏感測試失敗，且每次不同：800／1（`steam_password` 認證管理員）、800／1（`vision::resources` 本機鏡像）、`--test-threads=4` 799／2（`downloads` 換源）；失敗項單獨重跑皆通過。本機有 AdGuard 與 ESET 過濾網路，疑為本機 TCP 測試間歇失敗原因，未證實。NSIS 以同一快照手動打包。安裝檔在記錄 2052 時預選繁中已確認。真實帳號的無痕登入、Token 取得與自動關窗仍待使用者實測。

## 2026-12-15 v0.9.125／zh-TW-r12（Claude 接手）

- 接手者改為 Claude；施工與交付封存改放 `E:\ClaudeTemp\ProjectArchives`（`E:\CodexTemp` 只讀）。`scripts/zh-tw/build.ps1` 預設封存根目錄改為 `E:\ClaudeTemp\ProjectArchives`，仍接受 `E:\CodexTemp\ProjectArchives`。
- Token 認證：`open_token_login_url` 改以無痕視窗開登入頁（Chrome `--incognito`／Edge `--inprivate`），不帶 `--user-data-dir`、`--profile-directory`，不再於使用者瀏覽器 `User Data` 建立 `D2RHub-<帳號>` 設定檔，登入 Cookie 隨無痕視窗關閉丟棄。網址白名單、已存瀏覽器路徑及自動關窗保留；登入視窗以標題內含唯一標記辨識。Battle.net 帳號初始化與「為帳號開啟瀏覽器」仍使用帳號設定檔，未改。
- 安裝程式語言：Tauri NSIS 會把語言記在 `HKCU\Software\d2rhub\D2RHub` 的 `Installer Language`，原 MUI 讀到值就跳過選單；曾裝過上游簡中版的電腦因此直接進簡中。`src-tauri/windows/installer-hooks.nsh`（`installerHooks`）改為非靜默安裝一律顯示選單，記住或預設為簡中時預選繁中，簡中與英文仍可選；選單標題與說明改為繁中／英文。
- 來源 `1bc99b298415fc8bb1a279f668b3a76097354b0b`。正式 x64 NSIS `D2RHub_0.9.125_zh-TW-r12_x64-setup.exe`，11391994 bytes，未簽章，SHA-256 `BA325A16E8BBD81BFCAA69490F69B51C0C4F87F5EE42B87A18FE22A4FAB07BE1`。封存 `E:\ClaudeTemp\ProjectArchives\20261215_D2RHub_無痕Token與安裝繁中\r12-build`，manifest 在 `delivery/build-manifest.json`。
- 驗證：npm ci／build／check、Hub 與加工器格式及嚴格 Clippy、加工器測試 58 通過 7 忽略皆通過。Hub Rust 全套兩次各為 801 通過、1 失敗、23 忽略，失敗都是上游未修改的 `downloads::tests` 本機 TCP 換源測試（第一次 `missing_primary_switches_once`，第二次 `corrupt_primary_switches_once`）；`downloads::tests` 單獨重跑 5 次全過，屬全套平行負載下的間歇現象，不列為全套通過。因建置入口在該步中止，NSIS 以同一快照手動執行 `npm run build:nsis`，日誌 `logs/nsis-release-manual.log`。
- 安裝檔驗證：無記錄與記錄 2052（簡中）兩種情況都顯示語言選單並預選「中文(繁體)」，選定後歡迎頁為繁中；r11 在記錄 2052 時會直接進簡中歡迎頁（已重現）。無痕視窗實際開啟、Token 取得與自動關窗未在真實帳號上驗收。

## 2026-12-10 v0.9.125／zh-TW-r11

- 官方 v0.9.125，固定 Hub `180013c7b36de891aea3b103248def8b871cd4fb`。Hub CI 固定加工器 1.4.0-beta.31 `3dab28ffad54beea0ae4df2ae1a6de3adc42c3e2`。客製加工器 `6050c0eb2e909b4631c0ce3a443637c93bd6ba39`，CASC `a7fe4095f4ce445b9135b26509c5f60ae63d8c21`。
- 新版設定登錄仍為 14 頁。Steam 帳號、路徑和 Mod 與戰網版區獨立。Steam、瀏覽器與偵測路徑欄位使用目前的介面語言。下載同版覆蓋、備份位置及加工詳情由顯示層翻譯，路徑與原始事件保留。脫離設定頁仍可在背景工作收看時間線。
- 方案 FPS 在 Battle.net、Token、Steam 派發前核對暫存檔。保留 r7 的 loose Mod `savepath` 與上游 v0.9.125 的復原日誌；只有正在執行的方案覆蓋需要保護保留戰網時的系統設定。真實遊戲證據另見本輪驗收。
- 安裝版、實際建置來源、SHA-256、逐項結果與未驗事項見封存目錄 `E:\CodexTemp\ProjectArchives\20261210_D2RHub_繁中整合\090747`。以 `delivery/build-manifest.json`、`tests/全案繁中驗收表.md`、`tests/TZ逐項驗收.md` 為準。
- 此輪承接 r7，沿用獨立 TZ 展開／迷你／貼邊及原有三語入口。2026-12-07 已撤回的文字式 TZ 與技能計時不屬本次整合。
- r9 是本輪候選包。該包原生操作發現設定標題的儲存狀態有簡中殘字，r10 改由同一介面語言決定整個標題。TZ、場景統計和桌寵獨立視窗也隨語言更新 Windows 標題。 r10 試裝另發現舊翻譯會改寫切語草稿的標題及對話框名稱，r11 已使該文字直接遵從草稿語言；原生加工的固定 CASC 失敗前綴也改為繁中，原始路徑與底層診斷保留。
- r11 安裝包來源 `a18faefe4b69ce441a5ed04e9d67bbf676b1a575`。官方基準加 Hub 補丁重播後，Git tree 與實際建置來源相同。安裝完整雜湊及加工器來源見封存的交付 manifest。
- 正式 x64 NSIS `D2RHub_0.9.125_zh-TW-r11_x64-setup.exe`，11426745 bytes，未簽章，SHA-256 `B66E2F17A4391D7DDEFC43DE465F2D7931E0ED1EC5EB9EAA48EB2ECC6A879437`。隔離安裝比對主程式、加工器、24 項資源、兩次啟動與六組保留，隔離卸載和保護區前後核對通過。
- 最終 r11 原生重驗設定草稿三語、TZ 展開／迷你、預置位置貼邊與喚出、空／錯誤／晚到／跨輪與公開服務，以及六套星號、六組唯讀快捷鍵、六個帳號子頁、多次 Mod 切換及加工失敗時間線。CASC 錯誤的固定前綴繁中，原路徑和診斷保留。完整下載／解壓和成功加工、選配頁面及實體 4K 仍未驗。
- 離線手冊仍有 11 張上游原圖保留簡中像素及舊退場說明。正文已用繁中更新，圖內文字逐張留在封存。1920×1080 安裝版互動和 3840×2160 Edge 大字模擬分列。真實遊戲登入、FPS、跟房、辨識和雙 Esc／敵對退場在本輪隔離許可範圍外。

## 2026-12-07 r7 來源與驗收結果

- 官方 v0.9.124／674aff5e2a94f96027faabf0cad49adf1f3b1181。Hub 安裝包來源 c0492a0b8a13e18c747e9a86322fb92e7824dc95。CI 的加工器提交 c7968e15014601f52aa3a95f9ee96300dffec0cc，包內客製加工器提交 ccb814aa909e0c4fe919b2203fd3d9c709410502。
- Windows x64 NSIS 安裝包 D2RHub_0.9.124_zh-TW-r7_x64-setup.exe，11,210,278 bytes，未簽章，SHA-256 為 4EB6C148BDB761DD0AA14FD463C189A73799B69F40FDC8A6982442FA46F4B101。來源、補丁、manifest 與分項驗收封存在 `E:\CodexTemp\ProjectArchives\20261207_D2RHub_Mod存檔路徑與方案FPS\090335`。
- 原碼回歸使用 `mini/` 及 `../` 依序交接 60／30／30，核對帳號、版區、Mod 設定及原始宣告。完整前端檢查、Rust 格式與嚴格 Clippy 通過。Rust 完整重跑 781 通過、23 忽略。隔離安裝核對主程式、加工器、24 項資源及兩次原生啟動，解除安裝後保護資料一致。
- 使用者已在 r6 實證 `mini/` 的第 2 個遊戲內上限為 60，`../` 可套用方案設定。r7 的最終安裝版互動與保留 `mini/` 的真實 D2R 幀率待驗。分開查看封存的 `tests/逐項驗收.md`、`tests/user-game-comparison.json` 及安裝、卸載證據。

## 2026-12-04 r6 來源與驗收結果

- 官方正式版 v0.9.124／674aff5e2a94f96027faabf0cad49adf1f3b1181。Hub 安裝包來源為 a0031ecebf3d20059a7978de4af1cbe1582289fb。當版 CI 固定加工器 c7968e15014601f52aa3a95f9ee96300dffec0cc，包內客製加工器提交為 ccb814aa909e0c4fe919b2203fd3d9c709410502。
- 安裝包 D2RHub_0.9.124_zh-TW-r6_x64-setup.exe 為未簽章 Windows x64 NSIS，11,185,798 bytes，SHA-256 為 75ADA242C3AC36E659025CC8B9DE5C167E34EF9EC144049572AE96AFF6EAAC6E。交付封存在 `E:\CodexTemp\ProjectArchives\20261204_D2RHub_方案FPS修正\142000\release` 的 delivery，含完整來源、補丁與 manifest。
- 最終來源的 npm run check、Rust 格式與嚴格 Clippy、啟動及帳號設定分項回歸通過。隔離安裝核對 x64 主程式、加工器和 24 項資源，兩次原生啟動後六套常用方案和六組快捷鍵資料仍可讀，解除安裝通過。
- 快照按鈕的留白以四種瀏覽器寬度及繁中大字驗收，包含窄視窗說明換行。新增啟動訊息已核對繁中與原值保護。安裝版手動操作及真實 D2R 遊戲內幀率待驗。第 2、3、7 點詳見封存 `release/tests/逐項驗收.md`。

## 2026-12-04 r5 來源與驗收結果

GitHub 最新正式發布重新確認為 v0.9.124，固定上游 674aff5e2a94f96027faabf0cad49adf1f3b1181。加工器 1.4.0-beta.27 依 Hub CI 固定 c7968e15014601f52aa3a95f9ee96300dffec0cc，客製提交 ccb814aa909e0c4fe919b2203fd3d9c709410502，CASC 依賴 a7fe4095f4ce445b9135b26509c5f60ae63d8c21。最終封裝來源 5158083fd19cc1e1c26eacfe8bd7c1868e8b5292。

- 封存位於 E:\CodexTemp\ProjectArchives\20261204_D2RHub_方案快照與繁中補漏\112523。安裝包為 delivery/D2RHub_0.9.124_zh-TW-r5_x64-setup.exe，11,199,282 bytes，未簽章。SHA-256 為 81F1E21878170E99901AE9F9E8BBEA4E37C6D135EAB2CDF8F6155B2959BB7E30。來源、補丁及加工器附在 delivery，實際來源與雜湊見 build-manifest.json。
- 原碼和回歸核對快照、兩路 FPS、背景點擊、長方案名稱、繁中預填名稱及七個佈局預設。下載和加工訊息另查來源、數值和階段，並核對時間線、唯讀提示以及原始值。最終來源完整前端檢查、Rust 格式及嚴格 Clippy 通過，Rust 第三輪循序測試通過，前兩輪的本機 TCP 失敗保留在封存。
- 正式包隔離安裝核對主程式、加工器及 24 個資源。兩次啟動保留繁中、六套常用方案和六組快捷鍵，卸載及受保護資料檢查通過。
- 候選包 f3f341a 的實際 GUI 驗收通過雙開到八開、長常用名稱、快捷 FPS 60 改 30 且重啟保留、方案快照和新建／編輯及設定點背景保留草稿。候選包另外發現新建方案預填簡中，已在封裝來源補修。最終包開始原生 GUI 複核時收到實體 Esc 停止訊號；不把候選包結果填為最終包互動通過。
- TZ 三語與狀態有元件和 Edge 紀錄，候選包實際看見繁中同步文案並切入迷你。最終包完整原生巡頁、TZ 貼邊、三語互切、所有狀態、4K 實體、原生加工及真實遊戲未驗。手冊的 11 張原圖仍含簡中像素文字。分項結果見 delivery/驗證與交付報告.md、tests/全案繁中驗收表.md、tests/逐項驗收.md 和 tests/TZ逐項驗收.md。


## 啟動方案與帳號 FPS

- 帳號卡片的「快捷配置 → FPS」會自動儲存，加到該帳號的獨立遊戲設定。下次直接啟動該帳號或使用「啟動全部」會採用這個值。
- 在編輯方案的「方案 FPS 上限」填值並儲存，從該方案、常用方案或方案快捷鍵啟動。0 代表不限。「覆蓋帳號遊戲設定」控制其他遊戲設定是否隨方案保存，方案 FPS 欄位獨立有效。遊戲已在執行時會保留現有程序並提示先關閉，再從方案啟動。
- 「獨立遊戲設定 → 快照系統配置」從同版區讀取系統的 Settings.json，先填入方案草稿。r6 增加按鈕與說明、下方遊戲設定的留白，窄視窗讓說明另起一行。上方明填的解析度及 FPS 優先於快照。方案綁定佈局時，佈局提供位置、視窗模式與解析度，垂直同步等其他欄位仍可編輯。確認後按「儲存方案」。

2026-12-04 使用者確認第 7 點帳號快捷 FPS 有效，第 3 點在 `mini` Mod 上仍顯示 60。r6 的日誌顯示方案第 2、第 3 個帳號在 Token 啟動前都寫了 30，但寫入的是版區根目錄設定。2026-12-07 使用者用 `mini/` 和 `../` 對照，確認 `mini/` 使用 Mod 獨立設定，`../` 使用版區根目錄後，方案覆蓋可生效。

r7 依實際啟動 Mod 的 `modinfo.json` 決定本次方案設定檔。`mini/` 指向版區存檔目錄的 `mods/mini/Settings.json`，`../` 指向版區根目錄的 `Settings.json`。運行日誌會列出核對的 FPS 和設定檔路徑。Hub 暫存設定用完後會還原原檔，使用者可保留原 `savepath`。壓縮 MPQ 或缺少 `savepath` 宣告沿用版區根目錄。損毀或越界的宣告會回報錯誤。真實遊戲結果按版本與 Mod 路徑分開記錄。
- 新建和編輯方案點背景保留草稿。可透過儲存、取消、關閉或 Esc 離開。主頁常用方案按項目及名稱調整空間，空間不足時換行，保留六組常用星號與六組方案快捷鍵。

## r4 固定基準（歷史）

- Hub 正式版 v0.9.124，`674aff5e2a94f96027faabf0cad49adf1f3b1181`，2026-11-27 確認。
- 加工器 1.4.0-beta.27，固定 Hub CI 提交 `c7968e15014601f52aa3a95f9ee96300dffec0cc`，客製提交 `ccb814aa909e0c4fe919b2203fd3d9c709410502`。
- CASC 依賴 `a7fe4095f4ce445b9135b26509c5f60ae63d8c21`。此次繁中修訂為 **zh-TW-r4**。
- 本輪封存 `E:\CodexTemp\ProjectArchives\20261127_D2RHub_繁中整合\113923`。驗收表、版本、來源、雜湊與未驗事項以本輪交付報告及 manifest 為準。
- v0.9.124 的遊戲執行個體工作列設定移至「啟動策略」。外觀新增「介面動效」。Mod 管理的單一／批次 JCY 預設、來源切換、下載數量、解壓及失敗摘要使用同一顯示 formatter。
- 新增的帳號配置修復、啟動方案引用布局、分房與統計浮窗放入本輪清單。啟動方案名稱、原始布局欄位、遊戲設定及事件只讀取，翻譯在各顯示入口處理。

## r4 驗證與交付（歷史）

- Windows x64 NSIS 安裝來源 `978f4abd9ddd0e282d481aacfe9a4d470d391b42`。安裝包 `delivery/D2RHub_0.9.124_zh-TW-r4_x64-setup.exe`，11,209,892 bytes，SHA-256 `21CFE062AC874CE21BE1497F87DA11CA0C9A4A97315091C3A60616DA9311D0C4`，未簽章。完整來源、加工器、補丁及摘要見本輪 `delivery/build-manifest.json` 和 `delivery/SHA256SOURCES.txt`。
- 最終原碼的前端檢查、Hub Rust 格式／嚴格 Clippy／完整循序測試、加工器格式／嚴格 Clippy／測試通過。訊息核對包含下載量、來源切換、解壓、校驗、聲紋計數、JCY 例外及完成。帳號存檔設定與缺少 Token 的已知訊息走三語模板，原始診斷可展開。工作時間線元件使用合成進度驗證。
- 隔離安裝比對主程式、加工器及 24 個資源檔。兩次原生啟動均保留繁中、六套常用方案與六組快捷鍵。卸載已完成，受保護檔案、WebView 資料及遊戲程序集合一致。
- 最終包首次原生互動觀測收到實體 Esc 停止。候選包實際操作了 TZ 展開與迷你、三語、重啟、合成目前與下一輪，以及 NullHub／BoHub／LiteHub 繁中選取。最終包的 TZ、Mod、設定各子頁、唯讀欄位、實際進度與背景時間線仍待互動複核。3840×2160 大字、選配視窗與 NSIS 互動精靈也列為未驗。
- 本輪已查 11 張離線手冊原圖，圖內簡中及少數歷史用語仍在。加工圖內的「雙擊 Esc 下一局地獄」與辨識圖內的「敵對自動重開」是舊版用語。r4 程式與手冊正文的退場功能為只回大廳。
- 實際遊戲 CASC、帳號工作階段與遊戲內行為未驗。隔離加工嘗試止於 CASC 0xb，來源 12,764 個檔案雜湊一致。最新及候選包的證據、未驗條件、檔案與摘要，以本輪 `delivery/驗證與交付報告.md`、`tests/全案繁中驗收表.md` 和 `tests/TZ逐項驗收.md` 為準。

## 前次固定基準（歷史）

- Hub 正式版：`v0.9.123`，`e0f69ea6d4a44912d2b81baec67d1ac26ba641a3`。
- 加工器：`1.4.0-beta.26`，CI 指定 `44f7c42c8872e1b8f6457c4d2d0c7680c9bd9058`。
- 加工器 CASC 依賴：`TrayHard/casc-modern`，`a7fe4095f4ce445b9135b26509c5f60ae63d8c21`（由 Cargo.lock 固定）。
- 取得日期：2026-11-16。詳細資訊另見 `src/localization/buildInfo.json`。
- r3 安裝包執行碼來源：`c35376eea5b677269d688defc633aa2fb3a42c8a`。之後的預覽工具與文件維護另行記錄，不冒充已打包來源。
- 客製加工器：`9e57a3777c088033a285f0eb4e1e4f76117e6a0a`；版本 `1.4.0-beta.26`、協定 v7。
- r3 備份、圖片回饋、完整建置來源、檢查日誌、安裝驗證與交付檔：`E:\CodexTemp\ProjectArchives\20261117_D2RHub_繁中缺漏與下載檢查\093636`。
- r2 歷史封存：`E:\CodexTemp\ProjectArchives\20261116_D2RHub_繁中整合\161304`；r3 沿用相同且雜湊已核對的加工器成品，未重新客製加工器。

## 安裝與使用

執行本輪交付的 `D2RHub_<版本>_<修訂>_x64-setup.exe`，於 NSIS 語言選單選擇繁體中文（預設即為繁體中文），依安裝精靈完成。程式內進入「設定 → 外觀與介面 → 介面語言」，選擇「繁體中文」，再按「套用外觀」；沿用原設定保存，重新啟動仍有效。原簡中與英文選項保留。

在 Mod 加工功能勾選「雙擊 Esc 退房」後，局內 0.5 秒內雙擊 Esc 預設只離開目前遊戲，不載入角色、不進入下一局地獄；另勾「退出後直接開新房」才會自動開始下一局。敵對偵測同樣只離局，僅送出兩次 Esc（間隔 150 毫秒），避免離局後多餘按鍵。敵對功能組修訂為 r2，舊 r1 可作升級來源。既有 Mod 必須使用本版重新加工並重新啟動遊戲；原 Mod 不會因安裝 Hub 自動改寫。單擊、逾時後返回遊戲及一般建房／跟房控制器沿用上游流程。退場控制器在開啟後立即清理接收器，並在退出期限再次清理，成品驗證固定清理／退出／關閉的順序，防止重新開啟暫停面板後殘留接收器。實際返回遊戲大廳仍需用有效遊戲安裝及帳號驗收。

r26 起軟體更新檢查改看自己的儲存庫（見最上面 r26 的說明），不再提示作者的新版；作者有沒有新版要自己去看。Mod 和導航資源仍用作者的服務網址。程式不會下載或執行作者的安裝檔，避免覆蓋本機繁中與加工器修訂。

## 翻譯維護

`src/localization/locale.ts` 使用精確鎖定的 `opencc-js 1.4.2`，轉換器與字典隨安裝包離線提供。`taiwanTerms.ts` 集中保存詞組校正，避免單字替換。OpenCC 有時會把詞切錯（例如把「資源＋檔案」切成「資＋原始檔」、把「只」當成量詞「隻」），合併作者新版後要看一遍新增文案的繁體結果，切錯的詞用前後文夠長的詞組加進這個檔案，並在 `localization.ui.test.tsx` 補一筆。改完依序執行 `npm run sync:report`、`npm run sync:zh-tw`、`npm run build:offline-localization`；統計頁內嵌了用詞表，文案表又會讀統計頁，所以順序不能反。翻譯模板後才填入帳號、房名、路徑與其他原始資料；不得把設定、遊戲比對字串或使用者資料送入簡繁轉換器。

有既有文案入口的模組使用 `uiCopy`／`useUiCopy`／`withTaiwanLocale`。模組 formatter 必須另提供繁中模板，不能轉換已經填入私密資料的字串。舊頁面的 DOM 相容層只比對 `legacyCatalog.json` 內的固定文案與已知模板，保存原文與實際顯示值，並排除 `data-i18n-skip`、輸入值、程式碼及資料區。新模組不可依賴此觀察器作為主要翻譯入口。

來源文案更新後執行 `npm run sync:zh-tw`，審閱產生的目錄差異，再執行 `npm run check`。原生檔案對話框由 `src/platform/tauri/dialogs.ts` 轉換標題與篩選器名稱，路徑和回傳值不變；系統匣另有 Rust 三語文案。獨立手冊、統計頁有隨包提供的離線轉換入口；`check:offline-localization` 實測六種頁面／語言組合、四條手冊路線、27 個步驟、動態節點及角色／場景原文保護（以 jsdom 執行，報表畫布繪圖為模擬）。英文模式的獨立文檔沿用上游中文原文；已開啟的外部瀏覽器頁面須重新開啟才跟隨程式語言。手冊中的截圖、統計報表畫布及上游未提供翻譯的資料文字需另外人工核對。

## 本分支自有模組：符文之語追蹤器

上游沒有這個模組，整合新版時必須保留。前端在 `src/features/runewords`、`src/pages/RunewordTrackerWindow.tsx`、`src/runeword-tracker.tsx` 與 `runeword-tracker.html`；後端在 `src-tauri/src/capabilities/runeword_tracker.rs` 與 `src-tauri/src/commands/runeword_tracker.rs`，視窗權限在 `src-tauri/capabilities/runeword-tracker.json`。

- 模組 ID `runeword-tracker` 登錄於 `domain/config.rs`、`capabilities/mod.rs`、`settingsRegistry.ts`、`ModuleManagementPanel.tsx`、`disclosureCopy.ts` 與 `disclosureStorage.ts`；命令登錄於 `build.rs`、`lib.rs`、`window-commands.toml` 與 `contracts.ts`，缺一處會編譯失敗或無法呼叫。
- 配方與三語名稱放在 `runewords.json`，不寫進程式碼：否則 `catalog.mjs` 會把「鋼鐵」這類名稱收進翻譯目錄，連同名的帳號名稱也一起轉換。
- 進度依帳號 ID 分開儲存。清單取自現有帳號，只使用 ID、名稱與排序；已刪除帳號的進度會保留並標示「已刪除」，清除後才移除。主視窗沒有帳號變更事件，追蹤器在取得焦點時重新讀取。
- 「想做」與手上符文也依帳號存在同一個檔案（`wanted`、`runes`），沿用 schema 1，舊檔沒有這兩欄也能讀。手上符文只傳增減量（`runeword_add_runes`），連點才不會互相覆蓋。已刪除的帳號清除進度後，這兩項一併移除。匯出檔仍只含完成標記，與原網站相容。
- 搜尋在 `search.ts`：比對三語名稱與三語屬性；整句有命中就用整句，否則用空格拆成關鍵字，全部符合才算；中文縮寫（冷抗、攻速）只在原字找不到時才依字序比對。
- 「所有帳號」合計未刪除帳號的需求，手上符文合併計算。
- 視窗沒有系統外框（`decorations: false`、`transparent: true`、`shadow: false`），因為 Windows 10 不會把系統外框變圓角。標題列在 `TitleBar.tsx`；圓角由 `body.runeword-frame` 裁切，最大化時移除。視窗最外 4 像素是縮放感應區，內容要避開，否則抓不到捲軸。
- 顏色取自目前主題，不使用原網站的漸層與光暈；唯一例外是選取的符文固定用紅色（`--picked`，使用者指定）。符文方塊的輕重表示高、中、低階；左欄方塊名稱靠左、數字靠右，寬度以大字體下三個字為準。
- 項目 ID 沿用原網站（包含 `kings grace` 這類拼法），改動會讓使用者匯入舊進度時遺失標記。
- 遊戲改版若增減配方，更新 `runewords.json` 與 `model.test.ts` 的數量。
- 魔法屬性 `properties.json` 是產生檔，不手改。取得 [blizzhackers/d2data](https://github.com/blizzhackers/d2data) 新版的 JSON 後執行 `node scripts/runeword-properties.mjs <資料夾>`；遇到未知屬性或找不到配方會直接報錯，再於腳本補上句子。句子為本專案自行撰寫，因為資料表附的繁中字串是舊版翻譯，有誤譯。更新時一併修改腳本中的 `COMMIT` 與 `THIRD_PARTY_NOTICES.md`。
- 不要改用 d2r.world 的資料：其服務條款禁止擷取、下載與改作。

## 下次完整繁中化的盤點與驗收

先依當次上游實際入口建立全案繁中驗收表，放本輪封存的 `tests`；欄位與完成標準見[任務文件第三節](zh-TW-task-prompt.md#全案文案盤點與完整性標準)。逐一核對主頁／方案、全部設定登錄與子頁、初始化／聲明／彈窗、各獨立視窗、原生選單／對話框、離線頁及 NSIS。最小與完整模式、選配模組、延遲載入與新上游頁面也列入，不能只沿用 r3 的已測清單。

以下是已知容易漏掉的入口，作為查核起點；新版若搬動，沿實際呼叫鏈更新：

| 入口 | 必須保留的處理與驗證 |
| --- | --- |
| `settingsRegistry.ts`、設定中心與各 panel | 核對全部登錄頁及可達子頁，逐一記錄固定文字、模式、空白／錯誤／完成狀態；外層標題通過不能代表子元件通過 |
| `AppearancePanel.tsx` | 完整 draft 語言預覽、主題與描述、透明度、字型、工作列、浮窗連結及提示；檢查 `data-i18n-skip` 區域內的固定文案 |
| `AccountsPanel.tsx`、`gameSettings/fields.tsx` | 六個遊戲設定頁籤、label／title／options.label；保留遊戲設定鍵、選項值與編輯中資料 |
| `ShortcutsPanel.tsx`、快捷鍵控制器 | readonly value 的待錄製／錄製中／檢查中及 title／aria；原始鍵序列、六組選擇／錄製／清除、衝突與 F12 保護 |
| 視窗配置與 `displayName.ts` | 只翻譯程式產生的 `__launch_session_layout__` 尾綴；保存名稱與自訂名稱保持原值 |
| Mod 工作區、`modCapsules/model.ts` | 完整三語碼傳至子元件、分區／已安裝／下載頁及功能名；自訂 Mod／來源／未知 ID 保持原值 |
| `taskMessages.ts` 與 CI 固定加工器 | 逐一比較目前全部進度／計數模板，驗證單一與批次、下載／解壓／加工／驗證／完成／失敗、背景時間線及執行中切語言；12 項只是 r3 的歷史數量 |
| `Overlay.tsx` 與區域／統計 formatter | TZ 展開／迷你／貼邊、目前／下一輪／詳細地點、六種免疫提示、倒數、載入／錯誤／恢復／換輪；初始化與語言事件、API 原值保護 |
| `catalog.mjs`、`localize-modules.mjs` | JSX／TS／Rust 與 `uiCopy`／`tw`／`text`／`t` 固定模板片段不漏收；結構改變明確失敗、重跑冪等、私密資料斷言保留 |
| HTML／原生資源／圖片／畫布 | 文字來源及可控制範圍另列，不以 DOM 或字元掃描宣稱已完整覆蓋 |

驗收文字包含「視窗配置」、「啟動／圖形／音訊／地圖」、「點選錄製」及完整外觀／加工文案；依實際模板檢查確切內容。標準遊戲名稱需有台灣顯示對應，不能整塊排除 API 資料；使用者資料和未知診斷保持原值，列出分類理由。每次切語言從原文／模板重取，先翻模板再填原始變數。

先以真正元件和代表性事件補回歸，再於**最終安裝版**實際巡頁與操作。截圖回饋逐張對照，記錄完整／最小模式、三語、晚開、動態更新、重啟、較大字型與裁切；3840×2160 大字情境沒有可用環境時明列未驗。已知漏譯需修正並重建／重驗；有必要畫面未驗，報告保留未完成狀態。原碼檢查、jsdom、瀏覽器模擬、原生文字讀取、原生互動及真實遊戲分開列，不能用任一項代替其餘項。

## TZ 浮窗與 Mod 指派修正（歷史）

r19 起舊的 TZ 播報視窗已移除，由「TZ 追蹤條」取代。這一節的 TZ 部分只供追溯，Mod 指派的修正仍然有效。

TZ 的 `Overlay`／`TerrorZoneInfo` 現在使用完整語言碼，明確處理繁中固定標籤、動態狀態、模式提示、title／aria-label 與六種免疫提示。標準遊戲區域名稱經 `terrorZoneAreaNames.ts` 與 `terrorZoneTaiwanTerms.ts` 產生顯示值；未知或自訂名稱保持原值，API 回應、OCR 比對及快取不變。台灣名稱校正依據為 Blizzard 繁中 2.5 區域表。統計浮窗共用場景 formatter 與時間單位也已接入三語。

`assign_mod_capsule_to_account` 原本同步等待目錄鎖並執行磁碟工作，可能阻塞視窗／IPC。現在透過 `run_catalog_task`／`spawn_blocking` 在背景完成相同交易，保留目錄鎖、版本檢查與帳號資料保護。這是已確認的阻塞路徑修正；尚未取得使用者卡死現場的執行緒傾印，不能據此認定現場唯一原因。

最終 r3 來源的前端檢查為 85 個測試檔、471 項通過，其中 TZ 實際元件 11 項回歸涵蓋三語、各模式／狀態、語言事件、晚到與換輪、提示及原始資料保護；簡中帳號 Mod 選單另有三個內建 Mod、兩輪六次選取回歸。加工器沿用 r2 的 53 通過、7 忽略及相同 SHA 成品，r3 未重跑加工器測試。原生安裝版逐項結果以 r3 封存交付報告為準；r2 的 TZ 逐項清單仍保留未驗項，不能視為全部完成。

r3 依使用者圖片補上外觀整區、主題說明、帳號頁籤／遊戲欄位、唯讀快捷鍵、Mod 工作區完整語言碼及動態加工訊息。`taskMessages.ts` 對照固定加工器的 12 項文案及計數模板，與 Hub 已知模板共用於加工、批次、下載、背景工作及時間線。暱稱、Mod／來源名稱、路徑、未知功能 ID 和原始事件保持原值；只翻程式產生的 runtime 配置尾綴。

星號常用方案及「視窗快捷鍵 → 啟動方案快捷鍵」皆支援 6 組。前端選取、保存、後端正規化／數量驗證與 routing map 均已同步；第六組可保存及重讀，第七組受限制，衝突與 F12 保護保留。本人確認切至國際服可下載、原 r2 的 Mod 切換不再當機；沒有加入自動換分區或略過安裝目錄檢查的行為。

合成設定預設不啟用遊戲／輸入服務。本人已允許相同目的與範圍的隔離 TZ／Mod GUI 測試使用程式原有輸入監聽，接續不必重問；不延伸至正式帳號或遊戲啟動。功能聲明須由本人操作，已有本人合法接受的同一隔離 profile 可沿用；不得代按、預寫／複製接受紀錄或繞過閘門。

2026-11-17 本人已明確允許本次隔離 GUI 輸入監聽；同意範圍不必於接續時重問。r2 的兩輪安裝／共四次啟動／兩次解除安裝，以及 TZ 繁中展開文字與工具失敗紀錄，均在 r2 歷史封存。原生保護區域初始沒有真實帳號／遊戲設定檔，前後一致不代表真實帳號遷移。r3 的原生安裝與 GUI 狀態見本次交付報告，不能將元件測試當作安裝版畫面已通過。

r3 隔離安裝、24 個資源、兩次原生啟動及解除安裝通過；兩次啟動都保留 6 套常用方案與 6 組快捷鍵。原生主頁文字有「視窗配置」，但擷取重試仍逾時，鍵盤未取得可確認進展，設定頁／加工進度的完整互動與字型／裁切仍未驗。測試已停止並解除安裝，資料／紀錄保留。詳細對照、SHA 與 source manifest 在本次封存 delivery/驗證與交付報告.md。

## 合併作者的新版

1. 兩個儲存庫都先確認 `git status` 是乾淨的，再各自抓作者的新標籤：`git fetch upstream --tags`。遠端 `upstream` 只用來抓取，不推送。
2. 加工器先做。要用哪個 commit 看作者 Hub 新版的 `.github/workflows/` 裡指定的加工器版本。在 `zh-TW` 分支上合併那個 commit，解完衝突跑加工器測試。
3. Hub 在 `zh-TW` 分支上合併作者的新標籤。衝突以作者的新結構為底，再把這個版本的功能放回去。不要整份檔案蓋掉。
4. 有新元件時執行 `node scripts/zh-tw/localize-modules.mjs`，再執行 `npm run sync:zh-tw`。標了 `data-i18n-skip` 的元素不會自動轉繁中，要用 `useUiCopy`、`useChineseUiCopy` 或 `uiCopy`。
5. 後端會顯示在畫面上的新訊息，把簡中與英文加進 `src/localization/backendMessages.ts`；測試會檢查三種語言，並確認後端還有那句話。
6. 更新 `src/localization/buildInfo.json`：作者的版本與 commit、加工器的 commit、`processorCustomTree`（在加工器資料夾執行 `git rev-parse HEAD^{tree}`）和新的 `revision`。
7. 兩邊都提交、測試通過後再建置，並在建置安裝檔用的那個 commit 加標籤。

客製加工器以前靠 `customize-processor.py` 和修補檔套到作者原碼上，1.0.5 起改成加工器自己的 `zh-TW` 分支，合併時由 git 處理，不再有這兩個檔案。

## 專案說明（README）和附圖

`README.md` 前面列出和作者版本的所有差異，後面保留作者原本的說明。加工器的 `README.md` 也是這樣寫。每次改版都要一起更新：

- 新增、改掉或拿掉功能時，改「差異總表」和對應的章節；作者後來也做了同樣功能時，把那一列拿掉或改寫。
- 合併作者新版時，改最上面的作者版本號、「版本對照」，並把作者自己改過的說明合併進後半段。
- 兩個儲存庫的 Markdown 文件全部用繁體中文，包括作者原本的說明、更新記錄和 `docs`。合併作者新版時，`.md` 有衝突就先採用作者的內容（`README.md` 只換後半段作者的部分），再在 Hub 執行 `node scripts/zh-tw/docs.mjs`，兩個儲存庫會一起轉換；最後用 `node scripts/zh-tw/docs.mjs --check` 確認沒有簡體字。轉錯的詞加到腳本的 `DOC_TERMS`。
- `docs/user-guide.html`、`docs/stats.html` 和程式裡的文字維持簡體：它們是三種語言介面的來源，程式顯示時才轉成繁體。
- 寫進去的每一項都要對過 `git diff <作者標籤> HEAD`，不要只照前一版的說明改。
- 圖在 `docs/zh-TW-images`，設定畫面取自 `/visual-audit.html`（示範資料），面板圖取自 `tz_bar/render_tests.rs`、`skill_timer/render_tests.rs` 和浮動按鈕的測試畫面。畫面有改就重拍，不要放有帳號、房名或路徑的圖。這些圖不會放進安裝檔。
- 貼標籤之後又改了加工器的文件時，加工器最新內容會和 `buildInfo.json` 的 `processorCustomTree` 不同。重做舊版要用當時的標籤；做下一版時照「合併作者的新版」第 6 步更新。

## 再次建置

需要 Windows x64、Node.js 22 以上、Rust MSVC stable（含 rustfmt、Clippy）、Visual Studio C++ 與 Windows SDK、Python 3.10 以上（裝好 `scripts/publisher-requirements.txt`）和 WebView2。

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\zh-tw\build.ps1 -ArchiveRoot E:\ClaudeTemp\ProjectArchives\<日期>_D2RHub_<任務>\build
```

- `-ArchiveRoot` 必填，要在專案外面，日誌、`build-manifest.json` 和安裝檔都放在裡面。
- `-ProcessorRepo` 預設是旁邊的 `processor` 資料夾。`-PythonExe` 指定 Python。`-SkipTests` 只在同一個 commit 已經完整測過時使用。
- 建置直接在原本的資料夾進行，沿用編好的 `target`。兩個儲存庫都要是乾淨的，加工器的內容也要和 `buildInfo.json` 記的一樣，不符合會直接停止。
- 只編 NSIS 安裝檔，不連到作者的發布流程，也不簽章。
- Node.js 22 以上跑測試時會關閉 Node 的實驗性 Web Storage，改用 jsdom 的。
- 中文路徑下執行 Rust 測試時，由 `ascii-test-runner.ps1` 把測試的工作目錄換成英文路徑，測試內容不變。

編譯與離線測試不代表實際登入、遊戲內辨識、跟房或 Esc 退房已經驗收，要在有遊戲的電腦上另外確認。

## 文件更新封存

2026-11-27 更新這兩份維護文件，補齊全案盤點、圖片漏譯／加工訊息對照、最終安裝版驗收、六組方案與目前環境規則。改前備份、差異及文件檢查紀錄：`E:\CodexTemp\ProjectArchives\20261127_D2RHub_下次整合提示詞更新\101826`。本次沒有變更 `buildInfo.json`、程式碼或 r3 安裝包來源。

同日 r4 安裝與卸載完成後，補寫上述本輪結果及兩份文件。此次文件改前備份在 r4 封存的 `before/docs-before-results`，最終程式建置提交請使用本輪來源 SHA。
