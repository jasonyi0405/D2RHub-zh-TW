import catalog from "./legacyCatalog.json";
import { normalizeUiLanguage, toTaiwan } from "./locale";

const constants = new Set(catalog.strings);
const templates = catalog.templates
  .filter(parts => parts.join("").trim().length > 1)
  .sort((a, b) => b.join("").length - a.join("").length)
  // Adjacent variables have no visible separator; keep their combined raw data.
  .map(parts => parts.filter((part, index) => part || index === 0 || index === parts.length - 1));

function matchTemplate(
  value: string,
  parts: string[],
  translate: (source: string) => string,
  interpolate: (value: string, before: string) => string = data => data,
): string | null {
  const head = parts[0], tail = parts[parts.length - 1];
  if (!value.startsWith(head) || !value.endsWith(tail)) return null;
  let position = head.length;
  let result = translate(head);
  for (let index = 1; index < parts.length; index++) {
    const part = parts[index];
    const boundary = index === parts.length - 1 ? value.length - part.length : value.indexOf(part, position);
    if (boundary < position) return null;
    result += interpolate(value.slice(position, boundary), parts[index - 1]) + translate(part);
    position = boundary + part.length;
  }
  return position === value.length ? result : null;
}

/** Compatibility for the old DOM UI. Unknown strings/data are left untouched. */
export function translateLegacyCopy(
  value: string,
  language: string,
  english: (source: string) => string = source => source,
): string {
  const locale = normalizeUiLanguage(language);
  if (locale === "zh-CN") return value;
  const translate = locale === "zh-TW" ? toTaiwan : english;
  const core = value.trim();
  if (!core) return value;
  const leading = value.slice(0, value.indexOf(core));
  const trailing = value.slice(value.indexOf(core) + core.length);
  if (constants.has(core)) return leading + translate(core) + trailing;
  for (const parts of templates) {
    // Literal matching avoids regex backtracking on long paths and native errors.
    const translated = matchTemplate(value, parts, translate);
    if (translated !== null) return translated;
  }
  return value;
}

// Quoted names and Windows paths are user data even inside a known sentence.
const PRIVATE_DATA = /(“[^”]*”|「[^」]*」|"[^"]*"|[A-Za-z]:[\\/](?:[^：；，。\n]*[\\/])?[^\s：；，。（）]*)/;
const MESSAGE_BREAK = /“[^”]*”|「[^」]*」|"[^"]*"|(；|\n|：|: )/g;
// Processor diagnostics are not in the catalog; these words mark them as sentences rather than names.
const DIAGNOSTIC = /失败|无法|错误|未能|未找到|找不到|没有|不能|不是|不支持|不存在|不可用|不一致|已存在|已取消|已停止|已损坏|请先|请重|请检查|正在|缺少|无效|超时|必须|拒绝/;
const HAN = /[\u3400-\u9fff]/g;
const hanCount = (text: string) => text.match(HAN)?.length ?? 0;
// "{x}失败：{y}" says nothing about x, so these fragments are only a last resort.
const isFragment = (parts: string[]) => !parts[0].trim() && hanCount(parts.join("")) <= 4;
const sentenceTemplates = templates.filter(parts => !isFragment(parts));
const fragmentTemplates = templates.filter(isFragment);

/**
 * Taiwan copy for composed diagnostics such as `自动跟房：启动失败：<cause>`.
 * Every known layer is converted; names, quoted text and paths stay literal.
 * `cause` marks text that follows a colon, where a sentence is expected instead of a name.
 */
export function translateDiagnostic(value: string, cause = false): string {
  const core = value.trim();
  if (!core) return value;
  if (constants.has(core)) return value.replace(core, () => toTaiwan(core));

  const breaks = [...value.matchAll(MESSAGE_BREAK)].filter(match => match[1]);
  const useTemplate = (candidates: string[][]) => {
    for (const parts of candidates) {
      // A template that starts with data must not swallow an earlier layer that has its own copy.
      if (!parts[0] && breaks.length
        && (parts.length === 2 ? value.lastIndexOf(parts[1]) : value.indexOf(parts[1])) > breaks[0].index) continue;
      const translated = matchTemplate(value, parts, toTaiwan, (data, before) => {
        if (/[“「"']$/.test(before)) return data;
        const followsColon = /[：:]\s*$/.test(before);
        // A very short match outside a cause position is more likely an account name.
        return data.trim().length < 4 && !followsColon ? data : translateDiagnostic(data, followsColon);
      });
      if (translated !== null) return translated;
    }
    return null;
  };
  const splitAt = (at: RegExpExecArray) => {
    const head = value.slice(0, at.index), tail = value.slice(at.index + at[1].length);
    return (head.trim().length < 4 ? head : translateDiagnostic(head, cause)) + at[1]
      + translateDiagnostic(tail, cause || at[1] !== "；");
  };
  // Some copy contains "；" itself, so prefer the longest leading sentence that is known.
  const known = [...breaks].reverse().find(match => constants.has(value.slice(0, match.index).trim()));
  if (known) return splitAt(known);
  const sentence = useTemplate(sentenceTemplates);
  if (sentence !== null) return sentence;
  if (breaks.length) return splitAt(breaks[0]);

  const pieces = value.split(PRIVATE_DATA);
  if (DIAGNOSTIC.test(value) || (cause && hanCount(pieces.filter((_, index) => index % 2 === 0).join("")) >= 4)) {
    return pieces.map((part, index) => index % 2 ? part : toTaiwan(part)).join("");
  }
  return useTemplate(fragmentTemplates) ?? value;
}
