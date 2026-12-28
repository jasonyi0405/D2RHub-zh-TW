/** Display-only corrections, after OpenCC, for known standard area names.
 * Source: Blizzard zh-TW patch 2.5, area list (Acts I–V):
 * https://news.blizzard.com/zh-tw/article/23827590/ii-2-5
 * Never apply these to OCR keys, caches, accounts, or unknown/custom names.
 */
export const TERROR_ZONE_TAIWAN_TERMS: readonly (readonly [string, string])[] = [
  ["邪惡洞穴", "邪惡洞窟"],
  ["被遺忘的高塔", "遺忘之塔"],
  ["高塔地窖", "遺忘之塔地窖"],
  ["深坑", "地穴"],
  ["寢陵", "大陵墓"],
  ["祕密奶牛關卡", "哞哞農場"],
  ["秘密奶牛關卡", "哞哞農場"],
  ["神祕的奶牛關", "哞哞農場"],
  ["神秘的奶牛關", "哞哞農場"],
  ["碎石古墓", "古老石墓"],
  ["亡者大殿", "死亡之殿"],
  ["利爪蝮蛇神殿", "利爪蛇魔神殿"],
  ["神祕避難所", "秘法聖殿"],
  ["神秘避難所", "秘法聖殿"],
  ["塔·拉夏之墓", "塔拉夏的古墓"],
  ["剝皮魔叢林", "剝皮叢林"],
  ["剝皮魔監牢", "剝皮地牢"],
  ["殘破的神殿", "荒廢的神殿"],
  ["廢棄的寺廟", "廢棄的寺院"],
  ["外側大草原", "外圍荒原"],
  ["神罰之城", "罪罰之城"],
  ["混沌避難所", "混沌庇難所"],
  ["亞瑞特高地", "亞瑞特高原"],
  ["悲痛之廳", "怨慟之廳"],
  ["瓦特之廳", "沃特之廳"],
];
