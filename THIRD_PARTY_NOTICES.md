# 第三方聲明

D2RHub 自有原始碼與專案原創素材按根目錄 [MIT License](LICENSE) 提供。下列第三方
內容、上游作品、名稱與商標不因包含在本儲存庫中而改為 MIT。

## Bongo Cat 形象

`public/bongo-cat-*.svg` 是 D2RHub 專案作者繪製的原創檔案，並按專案 MIT License
提供。其貓咪敲擊鍵盤的形象和動作概念受到 Bongo Cat 網路形象啟發。該說明僅用於
承認靈感來源，不暗示原始形象作者對 D2RHub 的授權、贊助或背書。

## 符文之語追蹤器資料

「符文之語追蹤器」模組的配方資料、跨裝備共用配方規則與進度檔案格式改編自
[awdrrawd/d2r-runeword-collection-notes](https://github.com/awdrrawd/d2r-runeword-collection-notes)
（commit `85aed734`，Copyright (c) 2026 awdrrawd），依 MIT License 使用，授權全文見
[LICENSES/d2r-runeword-collection-notes/LICENSE](LICENSES/d2r-runeword-collection-notes/LICENSE)。
魔法屬性數值由遊戲資料表整理，資料表與技能名稱取自
[blizzhackers/d2data](https://github.com/blizzhackers/d2data)
（commit `51e7826e`，Copyright (c) 2020 blizzhackers），依 MIT License 使用，授權全文見
[LICENSES/d2data/LICENSE](LICENSES/d2data/LICENSE)。
介面為 D2RHub 重新編寫，未使用原網站的樣式或符文圖片。符文與符文之語名稱屬於
Blizzard Entertainment 的遊戲內容。

## Blizzard 名稱與商標

Blizzard Entertainment、Diablo、Diablo II、Diablo II: Resurrected、Battle.net
及相關名稱、標誌是 Blizzard Entertainment, Inc. 在美國和/或其他國家的商標或
註冊商標。

D2RHub 是獨立的非官方第三方專案，與 Blizzard Entertainment 不存在隸屬、授權、
贊助或背書關係。本儲存庫不隨原始碼分發 Battle.net 官方圖示。

參考：

- [Blizzard Logo and Trademark Guidelines](https://www.blizzard.com/en-us/legal/574308ba-d8db-44e9-bc64-76173f84a57e/blizzard-entertainment-logo-and-trademark-guidelines)
- [Blizzard Copyright Notices](https://www.blizzard.com/en-us/legal/5515ca11-1c96-42a0-b853-e7876a0d19bf/copyright-notices)

## 技能倒數的遊戲素材

技能倒數使用的下列檔案取自《暗黑破壞神 II：獄火重生》，著作權屬於 Blizzard
Entertainment, Inc.，**不適用本儲存庫的 MIT License**：

- `src/features/skillTimer/assets/icons`：85 張技能圖示。
- `src/features/skillTimer/assets/sounds` 的 `14.wav`～`19.wav`：野蠻人的吼聲。

它們只用來在畫面上辨認技能和提醒玩家。本專案沒有取得 Blizzard 的授權，也不主張任何
權利；要另外使用或散布這些檔案，請自行確認權利。同一個資料夾的 `1.wav`～`13.wav`
是本專案合成的，按 MIT License 提供。

## 其他依賴

npm 與 Cargo 依賴繼續適用各自上游授權條款。`package-lock.json` 和
`src-tauri/Cargo.lock` 只鎖定依賴版本，不改變或替代其授權條款。隨依賴分發時應保留
相應版權和授權條款文字。

## 專案作者提供的其他素材

根目錄及 `public/` 中的 D2RHub Logo、專案介面截圖、使用指引圖片和贊助收款碼由
專案作者提供。除本檔案另有說明外，這些專案原創素材按根目錄 MIT License 提供。

## JCY 背包與倉庫預設

JCY 已授權本專案透過 GitHub 和 Gitee 公開分發 `jcy-inventory-v1` 背包與倉庫預設。

## 本機繁中修訂的 OpenCC

`opencc-js 1.4.2` 採 MIT License；隨附的 opencc-data 字典採 Apache-2.0。原始版權、授權與第三方說明儲存於 `LICENSES/opencc-js/`，並隨安裝包提供。字典隨程式離線打包，沒有 CDN 或線上翻譯請求。
