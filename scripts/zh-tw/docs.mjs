// Keeps the Markdown of this repository and the processor in Traditional Chinese.
//   node scripts/zh-tw/docs.mjs           convert what a merge brought in
//   node scripts/zh-tw/docs.mjs --check   only list Simplified text that is left
// The user guide and program text stay Simplified: they are the source the interface converts from.
import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { Converter } from 'opencc-js';
import ts from 'typescript';

const root = path.resolve(import.meta.dirname, '../..');
const terms = ts.transpileModule(fs.readFileSync(path.join(root, 'src/localization/taiwanTerms.ts'), 'utf8'),
  { compilerOptions: { module: ts.ModuleKind.ESNext } }).outputText;
const { TAIWAN_TERMS } = await import(`data:text/javascript;base64,${Buffer.from(terms).toString('base64')}`);
// Words the interface never uses, found by reading the converted documents. Applied in this order.
const DOC_TERMS = [
  // Characters and words OpenCC takes apart wrongly.
  [/(?<=切換|清單|不是|是)隻(?=對|因|描述|允許|有|供)/g, '只'], [/併(?=兼容|合並|發布)/g, '並'], ['合並', '合併'], ['兼容', '相容'],
  ['分割槽', '分區'], ['目的碼指向', '目標代碼指向'], [/(?<=同|基礎|基礎物品|每個)程式碼(?=物品|克隆|同步|在完全|產生|，不|獨立|、類別| `)/g, '代碼'],
  ['迴游戲', '回遊戲'], ['資原始檔', '資源檔案'], ['復制', '複製'], ['下劃線', '底線'],
  // Permissions, licence and publishing.
  ['許可權', '權限'], ['許可', '授權'], ['第三方宣告', '第三方聲明'], ['釋出', '發布'],
  // "通過" stays where something passes a check, and is "透過" where it means "by way of".
  [/(?<!未|已|已經|全部|校驗|均|測試|驗證|檢查|\d |檔案)通過(?!校驗|後|。|；|，|、|（|：|標準|率|驗證|測試|執行驗證|完整簽名|帶內|身份檢查|故障測試|現有校驗|內容校驗|發布源校驗)/g, '透過'],
  // Repository, but not the stash in the game.
  [/(?<!背包與|背包和|背包\/|共享|完成)倉庫(?!格局|個人|、背包|內部)/g, '儲存庫'],
  // Software terms used in Taiwan.
  ['構建號', '組建編號'], ['構建', '建置'], ['引數', '參數'], ['訪問', '存取'], ['捕獲', '擷取'], ['聯網', '連線'], ['檢測', '偵測'],
  ['註釋', '註解'], ['進位制', '進位'], ['後設資料', '中繼資料'], ['組件', '元件'], ['常量', '常數'], ['全域性', '全域'], ['域名', '網域'],
  ['映象', '鏡像'], ['迴歸', '回歸'], ['流式', '串流'], ['回滾', '還原'], ['兜底', '備援'], [/只讀(?!取)/g, '唯讀'], ['運行', '執行'],
  ['字段', '欄位'], ['後綴', '字尾'], ['高亮', '突顯'], ['粘貼', '貼上'], ['全屏', '全螢幕'], ['彈窗', '對話框'], ['復現', '重現'],
  [/[復複]用/g, '重用'], ['令牌', '權杖'], ['憑據', '憑證'], ['閾值', '門檻值'], ['補丁', '修補檔'], ['自定義', '自訂'], ['嚮導', '精靈'], ['向導', '精靈'], ['文本', '文字'],
  ['點擊', '點選'], ['專用手柄', '專用把手'], ['手柄', '手把'], ['拖動', '拖曳'], ['賬', '帳'], [/物理(?= Ctrl|包| mods|目錄)/g, '實體'],
  ['對映', '對應'], ['臺', '台'], ['授權證', '授權條款'], ['客戶端', '用戶端'], [/(?<!版|基|日|根)本地(?!圖|區|獄)/g, '本機'], ['本機化', '在地化'],
  [/(?<!未|偵)檢出(?=\s|，|的|時|並| Hub|後)/g, '簽出'], ['儘可能', '盡可能'], ['先嚐試', '先嘗試'], ['銷燬', '銷毀'],
  [/擴充套件(?=物品|類別| ID|長度|現有|桌寵|點|到|本地|至| A2|陣列|假裝)/g, '擴充'], ['後續擴充套件', '後續擴充'],
  [/(?<=桌面|啟動|其他|D2R |Windows )應用(?!”|程式|用例)/g, '應用程式'], [/應用(?=內|資料目錄|圖示|殼|啟動或)/g, '應用程式'],
  [/應用(?=此|已有|帳號|結果|失敗|重試|到|變更|前後|前重新|後提示|使用者選定)/g, '套用'], [/(?<=未|後|最後|產生或)應用(?=的|，|；)/g, '套用'],
  [/(?<=\p{Script=Han}) ?回車 ?(?=\p{Script=Han})/gu, ' Enter '], ['回車', 'Enter'], ['幀率', '影格率'],
  ['接收視窗', '接收時段'], ['按鍵視窗', '按鍵時段'], [/已通過(?= `)/g, '已透過'], [/“([^”\n]*)”/g, '「$1」'],
];

const toTaiwan = Converter({ from: 'cn', to: 'twp' });
const toTraditional = Converter({ from: 'cn', to: 't' });
const toSimplified = Converter({ from: 't', to: 'cn' });
// Ordinary Traditional characters that OpenCC would also map to another one.
const SHARED = new Set('后里面只台了干斗丑谷范舍松系冬回曲朱冲郁咸云几卜伙佣仆价姜家据卷吁沈占参同向困夸奸岩布帘志愿抵才扎托折拐搜叶症秋咨凶熏涂炉烟游征佑余岳于尸胡蔑杆丰欲吃周采制准借吊群恒床核棱雇污泄注溪灶秘鱼腌虱蝎衹表赞踪迹锈霉你仿册升迭札峰弦念恤戚恶欧');
const known = new Map();
function simplified(character) {
  if (!known.has(character)) known.set(character, /\p{Script=Han}/u.test(character) && !SHARED.has(character)
    && toTraditional(character) !== character && toSimplified(character) === character);
  return known.get(character);
}
const isSimplified = text => [...text].some(simplified);
const han = /\p{Script=Han}/u;

function convert(text) {
  let result = toTaiwan(text);
  for (const [phrase, replacement] of [...TAIWAN_TERMS, ...DOC_TERMS]) result = result.replaceAll(phrase, replacement);
  return result;
}
// The README starts with this build's own text; the original's follows this line.
const ORIGINAL = /^(?=以下(?:是|保留)作者原本的說明)/m;
function convertDocument(source) {
  return source.split(ORIGINAL).map(part => {
    const lines = part.split('\n');
    const chinese = lines.filter(line => han.test(line));
    // A new document is converted as a whole, so lines of only shared characters get Taiwan terms too.
    // Converting Traditional text again would change correct words, so otherwise only the new lines are.
    if (chinese.filter(isSimplified).length * 2 > chinese.length) return convert(part);
    return lines.map(line => isSimplified(line) ? convert(line) : line).join('\n');
  }).join('');
}

const repositories = [root, path.resolve(root, '../processor')].filter(folder => fs.existsSync(path.join(folder, '.git')));
let left = 0;
for (const repository of repositories) {
  const files = execFileSync('git', ['-C', repository, 'ls-files', '-z', '--', '*.md'], { encoding: 'utf8' }).split('\0')
    .filter(file => file && !/(^|\/)(LICENSES|vendor)\//.test(file));
  for (const file of files) {
    const target = path.join(repository, file);
    const source = fs.readFileSync(target, 'utf8');
    const name = `${path.basename(repository)}/${file}`;
    if (process.argv.includes('--check')) {
      source.split('\n').forEach((line, index) => {
        const found = [...new Set([...line].filter(simplified))].join('');
        if (found) { left += 1; console.log(`${name}:${index + 1}: ${found}`); }
      });
      continue;
    }
    const result = convertDocument(source);
    if (result !== source) { fs.writeFileSync(target, result); console.log(`converted ${name}`); }
  }
}
if (left) { console.error(`${left} lines still have Simplified text.`); process.exitCode = 1; }
else if (process.argv.includes('--check')) console.log('Documents: no Simplified text.');
