# MPQ Mod 辨識與加工：實施規格

日期：2026-09-28。狀態：加工器 CLI 與 Hub 獨立解壓入口已實現，尚未發布資源更新。

## 當前落地互動（優先於下文初始設計）

使用者確認採用顯式兩步操作，不在「加工」中隱式解壓：

1. Hub 掃描 `mods/<name>/<name>.mpq` 普通檔案，加入原名預設，標記 MPQ 壓縮包，操作顯示「解壓」。此時 source_eligible=false，不可直接加工。
2. 點選解壓後，Hub 的 unpack_mod_capsule 命令呼叫加工器 capabilities 和 unpack-mpq CLI，展示進度與取消按鈕；無需選擇加工帳號，也不改帳號啟動參數。
3. 成功後重新整理同一個預設，顯示備份路徑及名稱轉義提示，操作切換為「加工功能」。使用者再自行點選加工，沿用原有新產物流程。
4. 普通目錄 Mod 仍顯示原加工操作。中斷事務保留原預設，點選解壓由 CLI 恢復；未恢復前阻止該 Mod 啟動/刪除/加工。
5. Hub 不連結 StormLib、不自行移動原包/寫轉換日誌；取消等待子程序退出後再呼叫 recover-mpq。

前後端能力欄位：requires_unpack、unpack_recovery_required；事件 mod-mpq-progress；命令 unpack_mod_capsule。實現位於 src-tauri/src/mpq_mod.rs 和 Mod 庫元件。

本機 debug 建置可呼叫同級 d2r-audio-mod 儲存庫的 Release 加工器以便聯調；正式建置只使用原有校驗過的加工器資源，發布時需要同步更新資源版本。能力不足明確提示更新，不嘗試讓舊加工器解壓。

驗證：新增介面測試覆蓋獨立解壓、同預設重新整理為加工、失敗與取消；Hub 呼叫真實加工器轉換 mini.mpq 副本的整合測試通過，原始下載包和 GUI 提取目錄不變。

以下為初始實施規格；涉及自動開始加工的描述，以以上顯式互動為準。

## 1. 目標與範圍

支援 `mods/<name>/<name>.mpq` 中的普通 MPQ 檔案作為預設 Mod。使用者選擇該源加工時，Hub 呼叫加工器 CLI 將其轉換成同路徑目錄，原 MPQ 留在同目錄的 back 中，然後按現有規則另建輸出 Mod。

首版只自動處理標準安裝佈局。掃描不遞迴匯入散落 MPQ，不自動修復外層名稱不匹配，不自動剝離包內巢狀的 Mod 外殼，不改帳號引用、源 Mod 名稱或使用者啟動參數。

普通壓縮 Mod 進入 create-with-source 流程；現有 processed Mod 的 augment/update 原位更新分支保持原規則。解壓本身不授予任何「已加工/聲紋就緒」資格。

## 2. 磁碟佈局與不變數

轉換前：`mods/Example/Example.mpq` 為檔案。

轉換後：

```text
mods/
  Example/
    Example.mpq/
      modinfo.json
      data/...
    back/
      <UTC時間戳>-<UUID>/
        Example.mpq
        conversion.json
        files.json
  Example-Enhanced/
    Example-Enhanced.mpq/
      modinfo.json
      data/...
```

事務期間在 Example 下增加 `.d2rhub-unpack-<UUID>/payload/` 和固定入口 `.d2rhub-unpack.json`。payload 內直接放包內資源；提交只把 payload 改名為 Example.mpq，不移動整個臨時工作目錄。

- backup 檔名保持 Example.mpq；唯一性由事務目錄保證，禁止覆蓋舊備份。
- 原壓縮包校驗值、大小記錄在 conversion.json；files.json 儲存規範相對路徑、大小、SHA-256 和可用的條目標識。
- 原包內 modinfo.json 原樣保留；首版要求其為合法 JSON，根目錄存在 data，且至少含一個有效資源。不能要求必須有 Excel 表。
- 包內若只有 Example/Example.mpq/data 等多餘外殼，返回 INVALID_MOD_LAYOUT，不能輸出多套一層的目錄。
- 不將 `(listfile)`、`(attributes)`、`(signature)` 等 MPQ 內部管理條目當作遊戲資源；保留其他普通資源的路徑與位元組。
- 使用者已有的外層說明檔案不動。原加工流程只複製源 .mpq 目錄，不複製 back、日誌或臨時目錄。
- 首版備份隨源 Mod 外層目錄一起保留；現有刪除 Mod 操作會刪除該目錄及其 back，刪除說明必須明確這一點。

## 3. 加工器 CLI 合同

在 d2r-audio-mod 新增三個命令，不修改現有 augment 的輸入語義：

```powershell
d2r-audio-mod.exe capabilities --json
d2r-audio-mod.exe unpack-mpq --source "D:\Games\D2R\mods\Example\Example.mpq" --events
d2r-audio-mod.exe recover-mpq --mod-directory "D:\Games\D2R\mods\Example" --events
```

capabilities 輸出：

```json
{"schema_version":1,"capabilities":["mpq_unpack_v1","mpq_recover_v1"]}
```

unpack-mpq 不接受 --name、--output 或 --overwrite；目標就是原檔案路徑。--source 必須為絕對路徑，父目錄與 stem 按 Windows 名稱規則匹配；保留磁碟實際拼寫。已是目錄時先處理未完成事務，再檢查佈局，返回 already_directory。

--events 下 stdout 只輸出逐行 JSON；診斷進 stderr。退出碼 0 才算成功；非零失敗，有事件時以 code 分類。completed 必須唯一且在提交日誌持久化後輸出。recover-mpq 無事務時返回 no_transaction。

```json
{"type":"progress","operation":"unpack_mpq","phase":"extract","percent":35,"message":"正在解壓源 Mod"}
{"type":"completed","operation":"unpack_mpq","report":{"schema_version":1,"status":"converted","mod_name":"Example","mod_directory":"D:\\Games\\D2R\\mods\\Example","mpq_directory":"D:\\Games\\D2R\\mods\\Example\\Example.mpq","backup_path":"D:\\Games\\D2R\\mods\\Example\\back\\<id>\\Example.mpq","transaction_id":"<id>","file_count":123,"uncompressed_bytes":456789,"archive_sha256":"<hex>"}}
{"type":"error","operation":"unpack_mpq","code":"UNRESOLVED_ENTRIES","message":"存在無法恢復原路徑的資源，未替換原 MPQ","recovery_required":false}
```

建議共享型別：StorageKind(directory/mpq_archive)、UnpackReport、RecoveryReport、ProcessorCapabilities、UnpackErrorCode。事件協議 schema 獨立於聲紋協議及加工配方版本，不能為解壓功能無故升級聲紋協議。

穩定錯誤碼至少包含：INVALID_MPQ、INVALID_MOD_LAYOUT、UNRESOLVED_ENTRIES、UNSUPPORTED_ARCHIVE、PATH_CONFLICT、UNSAFE_PATH、SOURCE_CHANGED、SOURCE_IN_USE、INSUFFICIENT_SPACE、EXTRACT_FAILED、COMMIT_FAILED、RECOVERY_REQUIRED、PROCESSOR_CAPABILITY_MISSING。

## 4. StormLib 整合與完整性邊界

加工器新增本機 stormlib-sys crate，建置為 Windows x64 靜態庫；透過 CMake/build.rs 接入。安裝使用者不需要編譯工具或額外 StormLib DLL。

2026-09-28 已通過官方遠端標籤和固定提交的檔案核對原始碼基線：

- 官方儲存庫：https://github.com/ladislav-zezula/StormLib.git
- 選用標籤：v9.40；固定提交：`6bb1882bd00ddbc3729cac5dac0fda81a61e5514`。`git ls-remote --tags` 返回該對應，標頭檔案 STORMLIB_VERSION_STRING 為 9.40。
- 固定版本原始碼：https://github.com/ladislav-zezula/StormLib/tree/6bb1882bd00ddbc3729cac5dac0fda81a61e5514
- 主庫授權條款：MIT；分發保留原 LICENSE，並核對打包的內建壓縮/加密依賴各自宣告。
- 該提交 CMake 最低版本為 3.10；顯式設定 `BUILD_SHARED_LIBS=OFF`、`STORM_UNICODE=ON`、`STORM_USE_BUNDLED_LIBRARIES=ON`、`STORM_BUILD_TESTS=OFF`。MSVC 執行庫配置需與 Rust 目標一致；靜態 StormLib 不等於自動靜態連結全部 CRT。
- Unicode 建置下外部檔案路徑介面使用 UTF-16；歸檔內部名稱仍遵循 StormLib 的 char 介面，FFI 不能把兩者混用。
- 禁止追蹤浮動 master。網頁抓取的 master 中繼資料可能滯後，版本以實際 tag/commit 和標頭檔案共同校驗。

2026-09-28 技術驗證進展：Windows x64 靜態編譯、Rust FFI 呼叫、中文路徑、Zlib/Bzip2 加密條目往返已通過。現有 NullHub 目錄唯讀重新打包再解壓，21270 檔案、78907956 位元組逐位元組一致。無 listfile 包確認出現 FileXXXXXXXX.xxx 佔位名稱。深層路徑需要擴充長度格式，Rust 連結需顯式 user32。可重複執行工具位於加工器 examples/stormlib-probe/，詳見其中 README.md。

隨後使用者提供下載目錄的原始 mini.mpq，已完成與 MPQEditor 手動提取成果對比：37811 檔案、5272788 位元組（包含 listfile），逐位元組及獨立 SHA-256 全部一致，原包摘要未變化。37660 個零位元組檔案必須保留。發現一個非 UTF-8 檔名，驗證工具透過 GUI 名稱反向還原原位元組完成唯一對應；這僅驗證對比，不代替正式轉換的編碼策略。完整條目覆蓋的一般證明、更多原包回歸、遊戲實際載入、事務恢復和正式 CLI/Hub 接入仍待完成。

FFI 封裝只暴露唯讀開啟、條目列舉、檔案讀取及關閉；用 RAII 關閉所有控制代碼。相關官方入口包括 SFileOpenArchive、SFileFindFirstFile/NextFile、SFileOpenFileEx、SFileReadFile、SFileGetFileInfo。優先自行按塊寫檔案，以便核對實際長度、計算摘要和限制輸出總量。

必須通過測試證明列舉覆蓋所有有效資源，不能用「列舉成功」代替「完整解壓」。建立有效條目集合，以條目標識和 locale 區分；補充 listfile 只能增加可解析名稱。遇到未知名稱、偽造的 FileXXXXXXXX 名稱且無法證明其是真實路徑、無法讀取、同路徑多 locale 無法無損落盤時，停止轉換。首版不做猜名、不取最後一個覆蓋、不自動下載第三方 listfile；缺名字的包明確不支援。

拒絕依賴外部基包才能恢復的 patch archive。首版遇到目錄無法表達的別名/多條目語義時拒絕，不承諾所有 MPQ 均可無損轉換。需要真實 D2R 樣本驗證的名字列舉問題，是發布門檻，不是留到 Hub 接入後再處理的細節。

路徑驗證先於建立檔案：拒絕絕對路徑、磁碟機代號、UNC、..、ADS、裝置名、尾隨點/空格、大小寫摺疊衝突、檔案/目錄衝突；統一包內分隔符。父目錄、back、事務目錄拒絕符號連結和重解析點。列舉階段統計總大小並檢查空間，寫入時繼續核對實際位元組數，空間不足不得進入提交。

## 5. 轉換事務和恢復演算法

CLI 在外層 Mod 目錄持有 OS 檔案鎖，程序退出自動釋放，unpack/recover 使用同一鎖。Hub 的程序內 mutation lease 不能代替這個鎖。原包讀取期間禁止共享寫入；提交重新命名前關閉 StormLib 控制代碼，複核檔案身份、大小和摘要，偵測外部替換則失敗。備份重新命名後再次核對摘要，再發布目錄。

固定日誌欄位：schema_version、transaction_id、mod_name、源大小/摘要、相對 stage/backup 路徑、檔案清單摘要、phase。路徑由固定命名規則重新推導並檢查，不能無條件信任日誌中的任意路徑。每次日誌變更使用臨時檔案寫入、flush/sync 和原子替換；檔案內容同步完成後才記錄 prepared。Windows 重新命名和持久化行為需通過故障測試驗證。

執行順序：

1. 校驗輸入和佈局；取得鎖，恢復已有事務。
2. 寫 extracting 日誌，建立獨佔臨時目錄，提取資源。原檔案仍在原位。
3. 校驗資源覆蓋、每檔案長度/摘要和 Mod 佈局；儲存 files.json，寫 prepared。
4. 寫 backup_pending，關閉控制代碼，原檔案以不覆蓋方式重新命名到唯一 back 目錄。
5. 校驗備份，寫 publish_pending；payload 以不覆蓋方式重新命名為 Example.mpq。
6. 寫 committed，儲存最終 conversion.json，刪除活動日誌和空工作目錄，輸出 completed。

恢復不能只信 phase；兩次重新命名的間隙必須按實際路徑及摘要判斷：

| 原路徑 | 匹配備份 | 恢復行為 |
| --- | --- | --- |
| 原始檔案 | 無 | 原包保持原位；只清理已驗證歸屬的本次臨時目錄，結束失敗事務 |
| 不存在 | 有 | 將備份以不覆蓋方式移回原路徑，記錄 rolled_back；下次轉換重新解壓 |
| 目錄 | 有 | 若尚未 committed，按完整清單校驗目錄；匹配則補記提交，不匹配則阻止使用並保留全部材料 |
| 原始檔案 | 有 | 若不是明確記錄的合法已完成狀態，視為衝突，保留雙方並報錯 |
| 其他組合/摘要不匹配 | 任意 | RECOVERY_REQUIRED；不猜測、不刪除可恢復資料 |

持久化 committed 後只做收尾，不因使用者後來編輯目錄而強制恢復舊包。日誌缺失時不遞迴尋找並刪除未知臨時目錄。每次恢復重複執行必須冪等。

Hub 取消 CLI 後必須等待子程序完全退出，再執行一次 recover-mpq。此恢復不沿用已取消任務的取消訊號；持有 mutation lease 直到恢復完成。整機或 Hub 崩潰則下次使用前恢復。後續 augment 失敗不還原已完成的源轉換。

## 6. Hub 呼叫順序與狀態

新增 InstalledMod/ModCapsule 欄位 storage_kind 和 requires_unpack。source_eligible 表示允許選擇為候選源，不保證一定解壓成功。掃描只做普通檔案型別及標準佈局辨識；StormLib 深度校驗在加工任務內執行，避免掃描每個壓縮包。副檔名不證明內容有效，非法 MPQ 加工時明確報錯。

當發現活動轉換日誌，即使原 .mpq 暫時不存在，也保留該預設身份並標記待恢復，不刪除帳號關聯、不建立第二個預設。壓縮包不跑依賴目錄的 lightweight inspect，也不授予功能組能力；轉換後重新執行已有憑證和源適用性校驗，不能繞過舊版加工 Mod 限制。

prepare_audio_mod_impl 的順序：

1. 取得現有 mod_mutations lease，解析遊戲安裝和帳號。
2. 恢復該源未完成的 MPQ 轉換，以及已有加工產物替換事務。
3. 校驗輸出名稱、衝突、功能選擇、源身份；拒絕輸出與源同名（忽略大小寫）。
4. 若為 MPQ 檔案：檢查加工器 capabilities，檢查所有相關執行執行個體佔用，呼叫 unpack-mpq。
5. 核對 completed 路徑確實是預期目錄，退出碼為 0，磁碟佈局和憑證通過現有校驗。
6. 呼叫原 run_audio_mod_generator(augment)，輸出新名稱；沿用現有輸出校驗及帳號繫結規則。
7. 成功或失敗均重新整理目錄/源狀態；若已經轉換成功，失敗提示同時顯示備份路徑。

進度區間建議：檢查 0–5、源轉換 5–30、加工 30–90、已有校驗和收尾 90–100。目錄源跳過轉換階段。介面卡增加 progress_floor，使用 floor + percent * (ceiling-floor)/100，防止第二個 CLI 重新從 0 開始導致倒退。

每次啟動相關遊戲安裝前，在現有啟動互斥範圍內檢查活動 MPQ 日誌並恢復；不能依賴 core_recovery_complete 的一次性快取。掃描可以只標記待恢復，不偷偷變更檔案。無法恢復時阻止相關 Mod 啟動/刪除/加工並給出具體路徑，不阻止無關安裝使用。舊加工器缺恢復能力時提示更新，不自行越過日誌啟動。

capabilities 結果按加工器實際資源身份（路徑及已校驗摘要）快取。舊加工器可繼續處理目錄源；只有 MPQ 轉換要求新能力。資源解析的舊版本回退不能導致反覆選擇不支援解壓的執行檔。

## 7. 檔案級實施清單

### d2r-audio-mod

| 檔案 | 操作 |
| --- | --- |
| Cargo.toml、Cargo.lock | 增加本機 StormLib 封裝依賴並鎖定建置依賴 |
| crates/stormlib-sys/（新增） | 官方原始碼版本、建置指令碼、最小 FFI、授權條款 |
| src/mpq/archive.rs（新增） | RAII 唯讀開啟、完整列舉、串流讀取 |
| src/mpq/layout.rs（新增） | 標準目錄、包內路徑、衝突和資源佈局驗證 |
| src/mpq/transaction.rs（新增） | 日誌、備份、提交、恢復和 OS 檔案鎖 |
| src/mpq/mod.rs（新增） | unpack/recover 入口、報告、事件與錯誤碼 |
| src/main.rs | 三個命令獨立參數解析、幫助文字、JSON 事件輸出 |
| src/generator.rs | 保留現有 find_source_layout 和複製加工語義；增加銜接回歸測試 |
| README.md、LICENSE/第三方說明 | CLI、支援範圍、備份位置和靜態庫授權 |

### D2rHub

| 檔案 | 操作 |
| --- | --- |
| src-tauri/src/audio_mod.rs | InstalledMod 欄位；prepare 轉換前置步驟、失敗恢復和重新校驗 |
| src-tauri/src/audio_mod/validation/mod.rs | 檔案/目錄辨識；待恢復狀態；轉換後原有憑證驗證 |
| src-tauri/src/audio_mod/mpq.rs（新增） | unpack/recover 子程序適配、報告校驗、待恢復日誌發現 |
| src-tauri/src/audio_mod/generator.rs | 重用事件機制並增加進度起點 |
| src-tauri/src/mod_catalog.rs、domain/mod_catalog.rs | 儲存型別與待恢復狀態傳到預設；保持名稱身份；刪除處理活動事務 |
| src-tauri/src/commands/launch.rs | 所有實際啟動入口的每次恢復檢查，不侷限一次性初始化 |
| src-tauri/src/mod_resources.rs | 能力探測、快取、MPQ 所需資源版本選擇 |
| src/store 下對應 DTO、features/mods/workflow | 新欄位、create-with-source 路由、進度和失敗後重新整理 |
| src/features/modCapsules 及 Mod 庫展示 | MPQ 標記、待恢復提示、刪除含備份說明 |
| resources/mod-resources-v2.json 及發布指令碼 | 經測試的新加工器資源版本/摘要/大小；沿用現有分發流程 |

不動當前工作區其他文件整理變更。

## 8. 實施順序和階段退出條件

1. **StormLib 技術驗證**：本機靜態編譯；人工建立可控包並讀取；驗證一個真實 D2R Mod 的條目完整性、中文安裝路徑和標準目錄。無法證明完整列舉則先解決，不能繼續發布轉換功能。
2. **CLI 轉換與恢復**：實現 unpack/recover/capabilities；故障注入覆蓋每個日誌寫入和兩次 rename 前後。退出條件為任意中斷均保留可恢復原包，冪等恢復通過。
3. **Hub 後端接入**：掃描型別、源轉換、能力檢查、每次啟動恢復、進度及報告校驗。先跑真實 CLI 整合測試，再接 UI。
4. **前端接入**：普通 MPQ 可以選作新加工源，顯示說明和備份路徑；轉換後身份不變，失敗可直接重試。
5. **發布驗證**：加工器 release 建置、無開發依賴乾淨機器驗證、實際遊戲載入轉換前後對比、更新資源清單，然後發布 Hub 支援。

每階段完成再進入下一階段；使用者本次要求為設計，以上是後續開發順序，不表示已經執行。

## 9. 驗收用例與執行命令

自動化測試使用 StormLib 建立的小型測試包，不依賴使用者原始 Mod；真實遊戲驗證另列，不能以單元測試代替。

| 用例 | 必須斷言 |
| --- | --- |
| 正常壓縮包 | 轉換後相對路徑/位元組與輸入資源一致，備份 SHA-256 與原包一致 |
| 中文路徑、空格、大小寫副檔名 | 保留實際名稱，CLI 參數不經 shell 拼接，正確落盤 |
| 巢狀外殼、損壞包、未知條目、多 locale | 轉換失敗，原包仍可用，不發布部分目錄 |
| 路徑穿越、大小寫碰撞、連結 | 在寫出越界資料或覆蓋前失敗 |
| 解壓中磁碟滿、原包被佔用/替換 | 不發布新目錄，錯誤明確 |
| 每個持久化/重新命名邊界 kill | 恢復後得到原檔案或已完整驗證的目錄，備份不丟 |
| 連續兩次轉換/恢復、兩個 CLI 併發 | 冪等或鎖衝突，不覆蓋備份、不重複提交 |
| 轉換成功但 augment 失敗 | 保留目錄源和備份，預設身份不變，重試跳過解壓 |
| 轉換後完整加工 | 新 Mod 驗證通過，目錄源逐檔案摘要不變，不複製 back |
| 無 Excel 的 Mod | 解壓允許通過，具體加工能力由現有邏輯決定 |
| 解壓後暴露舊加工憑證 | 重跑憑證校驗，不能借壓縮形式繞過限制 |
| 舊加工器 | 目錄源正常，MPQ 明確提示更新，不啟動轉換 |
| Hub 取消與重啟 | 先等待子程序退出再恢復；後續啟動不會使用中間態 |
| 正在使用源 Mod | 轉換前阻止，並指出佔用執行個體 |
| 掃描 back 與臨時目錄 | 不產生額外預設，未完成事務不丟失原預設引用 |

建議檢查命令（新增測試按此組織，當前尚未實現）：

```powershell
# D:\pro\d2r-audio-mod
cargo test mpq
cargo test
cargo build --release

# D:\pro\D2rHub
cargo test --manifest-path src-tauri/Cargo.toml mpq
cargo test --manifest-path src-tauri/Cargo.toml audio_mod
npm run check
npm run build
```

真實驗收：同一標準 MPQ Mod 先執行記錄表現，關閉全部相關執行個體，轉換後以原名稱和原參數執行；再加工到新名稱並執行，檢查所選功能、原始檔摘要、備份摘要與帳號預設引用。測試用例和記錄全部通過後才能更新分發資源。

參考：[StormLib 官方原始碼與介面](https://github.com/ladislav-zezula/StormLib)。
