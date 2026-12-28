import type { UiLanguage } from "../../localization/locale";
import { RUNEWORD_COPY, itemName } from "./copy";
import { RUNE_BY_NUMBER, progressBackupLine, summarize } from "./model";
import type { TrackedAccount } from "./progressStore";

/** A readable list followed by the backup line that both this module and the website import. */
export function progressReport(account: TrackedAccount, language: UiLanguage, now: Date): string {
  const copy = RUNEWORD_COPY[language];
  const { done, total, needed, remaining } = summarize(account.completed);
  const rune = (number: number) => `${itemName(RUNE_BY_NUMBER.get(number)!, language)}(#${number})`;
  return [
    copy.report.heading,
    `${copy.report.account}: ${account.name}`,
    `${copy.report.exportedAt}: ${now.toLocaleString(language)}`,
    copy.progress(done, total),
    "",
    `== ${copy.neededRunes} ==`,
    ...needed.map((item) => `${rune(item.rune.number)} x${item.count}`),
    "",
    `== ${copy.report.remainingHeading} ==`,
    ...remaining.map((word) => `${itemName(word, language)} [${copy.sockets(word.sockets)}] ${word.runes.map(rune).join(" + ")}`),
    "",
    copy.report.backup,
    progressBackupLine(account.completed, now),
    "",
  ].join("\n");
}

export function reportFileName(account: TrackedAccount, language: UiLanguage, now: Date): string {
  const part = (value: number) => String(value).padStart(2, "0");
  const date = `${now.getFullYear()}-${part(now.getMonth() + 1)}-${part(now.getDate())}`;
  return `${RUNEWORD_COPY[language].exportName}_${account.name}_${date}`;
}
