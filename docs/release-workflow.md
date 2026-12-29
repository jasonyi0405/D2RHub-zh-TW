# 一鍵發布工作流

本頁是當前唯一的維護者發布入口；資源協議細節見 [雙源更新協議](dual-source-updates.md)。

日常使用儲存庫根目錄的 `release.cmd`（雙擊），選擇 **軟體（含加工器） / 三個Mod / 全部**。指令碼自動準備檔案並顯示版本、相容範圍、大小；輸入 `p` 上傳雙端，輸入 `s` 上傳並提升軟體正式版，直接 Enter 則僅保留準備結果。選擇「補傳已有任務」可恢復失敗的發布，不重新建置。

## 首次配置

需要 Windows、Python 3.10+、PowerShell、GitHub CLI。建置軟體還需要專案開發環境（Node.js、Rust、Windows 建置工具），建置加工器需要 Rust。先執行：

```powershell
python -m pip install -r scripts/publisher-requirements.txt
gh auth login
```

現有本機的 Gitee 憑證繼續使用 `%LOCALAPPDATA%\D2RHub-Publisher\config.json` 及 DPAPI 加密權杖。換電腦需要重新配置憑證，不能複製另一 Windows 使用者的加密權杖使用。權杖不填寫在命令列、原始碼或發布配置中。

首次執行自動產生 `%LOCALAPPDATA%\D2RHub-Publisher\workflow.json`。選單「修改本機路徑配置」可以調整：

| 欄位 | 用途 / 預設值 |
| --- | --- |
| `processor_repo` | 主儲存庫相鄰的 `d2r-audio-mod` 原始碼儲存庫（支援 Git worktree） |
| `mods_root` | `C:\Diablo II Resurrected\mods` |
| `output_root` | 首次執行所在儲存庫的 `artifacts\releases` |
| `publisher_config` | 已有發布憑證設定路徑 |

相對路徑以設定檔目錄為基準。路徑配置與憑證在 Git 外，`artifacts` 也不提交。可以用 `-Config` 指定另一份本機路徑配置。

## 命令列：使用者與代理使用同一入口

在儲存庫根目錄執行；無需手動複製安裝包、填寫 spec 或計算摘要。

```powershell
# 互動選單，也可雙擊 release.cmd
.\release.ps1

# 只准備，不上傳
.\release.ps1 -Target mods

# 自動準備並發布指定類別
.\release.ps1 -Target mods -Publish
.\release.ps1 -Target software -Publish
.\release.ps1 -Target all -Publish

# 正式發布軟體，同時維護舊用戶端依賴的 GitHub latest
.\release.ps1 -Target software -Publish -Promote

# 網路失敗後重用原始檔案補傳；路徑取自上一輪輸出
.\release.ps1 -Resume "D:\release-jobs\20260928090000-example" -Publish
```

`npm run release -- --target mods --publish` 是對應的 Python 命令列入口。`--resume` 與 `--target` 互斥；`--promote` 必須同時使用 `--publish`，且任務必須包含軟體。

## 檔案從哪裡來

- **軟體**：從執行指令碼所在的乾淨 Git 提交準備。核對快照內 npm、Cargo、Tauri 版本一致，執行前端和 Rust 檢查，再執行鎖定依賴的 NSIS 建置，並核對 EXE 內嵌版本。不會誤取歷史 `target` 中的舊安裝包。
- **加工器**：從配置的乾淨 Git 儲存庫準備。先執行 Rust 格式、Clippy 和測試，再執行 `cargo build --locked --release`，檢查程式實際 `--version` 與快照內 Cargo 版本一致。
- **三個 Mod**：從配置目錄讀取 `LiteHub`、`BoHub`、`NullHub`。支援舊 `generation-manifest.json` 與當前成品的 `enhancement-manifest.json`；校驗來源、方案、實際遊戲資料版本。當前成品還核對 `mod-version.json`、Mod 名稱、完整檔案列表及每個檔案的大小和 SHA-256；拒絕加工清單、符號連結和重解析點。只去除 Hub 安裝記錄與可由同目錄 TXT 產生的 BIN 快取，規範化舊產生清單中的本機路徑。ZIP 使用固定時間和屬性，相同內容得到相同檔案。

軟體和加工器先透過 `git archive` 匯出當前提交的原始碼快照，再在本次任務獨立的原始碼及建置目錄執行建置。未跟蹤的歷史權限檔案、舊建置快取和本機檔案不會混入原始碼，建置不會改寫原工作區；原始 Mod 也不會被修改。完成後得到一個時間戳任務目錄，包含安裝包/ZIP、自動產生的 `software.json` / `resources.json`、每個 Mod 的檔案摘要、記錄原始碼提交與檔案摘要的 `job.json`。準備未完成時不會產生可發布任務。

正式軟體發布頁使用 `D2RHub v版本號` 標題。準備階段從原始碼快照的 `docs/releases/v版本號.md` 讀取發行說明，固定上海時區發布日期與來源提交，隨任務摘要儲存；缺少或空白說明會在建置前報錯。提升正式版時同步寫入 GitHub 和 Gitee，補傳重用準備時的說明，不讀取後來改動的工作區文案。舊發布任務保留現有正文。

**版本仍由開發者維護**：軟體與加工器讀取原始碼版本，不擅自遞增；同版本重新建置得到不同內容時，發布器會拒絕。Mod 版本自動以 UTC 時間產生；與當前雙端資源摘要相同的檔案保留原版本，不重複上傳。首次遷移舊打包格式時 ZIP 位元組可能不同，會形成一次新資源版本。

資源相容範圍與協議通道讀取儲存庫的 `resources/mod-resources-v2.json`。協議發生破壞性變更時，應先審查並更新此相容宣告，工作流不會猜測相容性或自動放寬範圍。

加工器只隨 Hub 安裝包發布。軟體準備會先從加工器原始碼快照完成檢查和建置，將同一 EXE 放入 Hub 快照的 `src-tauri/processor/`，再檢查和建置 Hub。兩份原始碼及檢查記錄均寫入任務。獨立 `processor` 發布目標已移除，資源目錄只包含三個 Mod。開發建置透過 `npm run build:processor` 準備資源，可用 `D2RHUB_PROCESSOR_REPO` 指定原始碼位置。

發布前同步兩個原始碼儲存庫，並將 CI 的加工器 checkout `ref` 固定到本次加工器提交，避免以後重跑 CI 時讀取變化的 main。Hub 版本同步維護 `package.json`、`package-lock.json`、`src-tauri/Cargo.toml`、`src-tauri/Cargo.lock` 和 `src-tauri/tauri.conf.json`；版本說明寫入 `docs/releases/` 並連結更新記錄。已準備的資源任務不修改 spec 或摘要，使用原任務 `-Resume ... -Publish` 發布。

不再繫結 Hub 和加工器軟體版本。更新模組時同步修改對應協議和結構驗證，不能讓舊佈局冒用新模組版本。

**產生記錄不能代替遊戲內驗收。** 當前成品會重新核對 `enhancement-manifest.json` 中的檔案摘要；舊產生格式仍只能證明產生時的宣告。工作流會攔截可辨識的加工記錄並儲存準確摘要，保留原有 `runtime_verified` 狀態；不會把 `verified_output_integrity` 當作執行行為的證明。

## 發布 JCY 背包與倉庫預設

預設透過 GitHub 和 Gitee 的 `jcy-inventory-v1` 資源附件分發。安裝包只包含資源的大小、SHA-256 和鏡像地址。Hub 僅在加工需要該預設時下載，已有有效快取或可直接重用的當前配方無需連線。

```powershell
python scripts/publish-jcy-inventory.py --source ..\d2r-audio-mod\resources\private-inventory.preset.gz --output artifacts\jcy-inventory-v1
```

來原始檔必須匹配 `resources/jcy-inventory-v1.json`。確認有權公開分發預設素材後，新增 `--publish` 上傳並按用戶端使用的地址匿名下載校驗。重複執行會重用並校驗已有同名附件，驗證結果寫入輸出目錄的 `verification.json`。調整預設內容時使用新的資源版本、檔名和摘要。

安裝器打包會驗證加工器具備 `jcy_inventory_preset_v1`。建置和發布使用支援外接預設的加工器提交，並將 CI 的加工器 checkout 固定到該提交。

## 發布前檢查與原始碼對應

新任務在歸檔出來的原始碼快照中執行檢查，任何檢查失敗都會停止準備，不產生可發布的 `job.json`：

- Hub：`npm ci`、`npm run check`、Rust 格式檢查、帶 `--locked` 的嚴格 Clippy（所有 targets/features）和 Rust 測試，然後建置 NSIS。
- 加工器：Rust 格式檢查、帶 `--locked` 的嚴格 Clippy（所有 targets/features）和 Rust 測試，然後建置 release EXE。

`npm run check` 彙總 TypeScript、前端測試、手冊和發布器檢查，需要先安裝 Python 發布器依賴。任務目錄中的 `verification-hub.json` / `verification-processor.json` 記錄原始碼提交、原始碼快照摘要、各條命令、執行目錄、時間和退出結果；schema 2 的 `job.json` 同時固定證據檔案摘要。補傳會核對這些證據與來源一致，不補做或偽造原任務的檢查結果。

自動檢查不執行被忽略的真實遊戲用例，也不能代替登入、音訊、跟房和升級驗收。發布前仍需按 [實機驗收記錄](REFACTOR_ACCEPTANCE.md) 驗證受影響流程。

Hub 安裝器的 `source_commit` 來自用於 `git archive` 的完整提交 SHA，並與 `job.json` 的 `hub_commit` 交叉核對。上傳前該提交必須已經存在於 GitHub；軟體標籤使用此提交建立，已有標籤若指向其他提交則在上傳任何一端前拒絕發布，不再預設指向當時的 main。GitHub 忽略已存在標籤的 `target_commitish`，因此工作流還解析實際標籤提交。[GitHub Release API](https://docs.github.com/en/rest/releases/releases#create-a-release)

Gitee 儲存庫只鏡像附件，不鏡像 Hub 原始碼；兩端軟體清單均記錄同一個 GitHub 來源 SHA。資源/索引標籤仍屬於各自資源儲存庫。舊 schema 1 任務可從已有 `job.json` 讀取 `hub_commit` 後補傳，保留其原始位元組與既有校驗，不給舊任務追加新的檢查宣告或重新建置；缺少來源、來源不一致或已有錯誤軟體標籤時必須先解決記錄問題，工具不會改寫已發布標籤。

## 發布、重試與正式版

底層仍呼叫 `publish-downloads.py`：同一份位元組分別上傳 Release 附件，匿名下載驗證後才更新清單。重跑已有任務先核對全部檔案及 spec 的摘要；任何修改均阻止上傳。每次補傳使用更高 revision 和獨立的 `attempts` 報告，不會重建檔案或覆蓋同版本不同內容。

退出碼：`0` 成功（或僅準備成功）；`1` 失敗；`2` 已有平台可用，但鏡像未完成。鏡像失敗時用同一任務補傳，不要重新執行建置命令代替補傳。

**`-Publish` 會更新新用戶端實際讀取的清單，已經是對外發布。** 對應軟體 Release 預設保留 prerelease，舊用戶端的 `/releases/latest` 不變化。`-Promote` 在雙端完整驗證後，將該軟體 Release 提升為正式版；拒絕把 GitHub latest 降到更低版本。資源和索引永遠不提升為軟體 latest。跨平台操作不是原子事務，中斷後仍需補傳/重試。

建置快取和發布任務不會自動刪除，便於複核和補傳；磁碟空間不足時由發布者清理不再需要的舊任務。尚未接入「合併 main 自動建置發布」，需要主動執行入口。

`npm run package:mod-resources` 保留為只准備 Mod 的相容別名，等價於 `npm run release -- --target mods`。舊 v1 打包指令碼已停止寫檔案；舊清單與舊附件仍保留相容。

發布前需要完成 [貢獻指南](../CONTRIBUTING.md) 中對應實機驗收。準備成功說明原始碼檢查與產物校驗通過；上傳及提升正式版仍由維護者顯式選擇。

驗證：`npm run test:publisher`。測試覆蓋確定性打包、加工目錄攔截、資料版本不符、檢查失敗阻止建置、證據及任務篡改、失敗補傳、未變化資源跳過、原始碼與標籤一致性、舊任務相容，以及超過 100 個歷史快照時的附件分頁。測試使用隔離目錄和模擬發布介面卡，不上傳實際檔案。
