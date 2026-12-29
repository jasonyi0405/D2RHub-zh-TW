import type { AccountMeta } from "../../store/types";
import "./accountInit.css";

const LOCALES = [{ value: "zhCN", label: "简体中文" }, { value: "zhTW", label: "繁體中文" }, { value: "enUS", label: "English" }];

/** What the launcher uses for an account that has no language of its own. */
const regionLocale = (region?: string | null) => {
  switch (region?.toUpperCase()) {
    case "KR": case "GLOBAL": case "ASIA": return "zhTW";
    case "NA": case "US": case "AMERICAS": case "EU": case "EUROPE": return "enUS";
    default: return "zhCN";
  }
};

export const accountLanguages = (account: Pick<AccountMeta, "region" | "language" | "voicelanguage">) => ({
  language: account.language || regionLocale(account.region),
  voice: account.voicelanguage || regionLocale(account.region),
});

interface Props {
  /** Keeps the radio groups of two places apart. */
  name: string;
  copy: { language: string; voice: string };
  language: string;
  voice: string;
  setLanguage: (locale: string) => void;
  setVoice: (locale: string) => void;
}

/** The text and voice language a Token launch starts the game with. */
export function AccountLanguageFields({ name, copy, language, voice, setLanguage, setVoice }: Props) {
  return <div className="account-init-languages">
    {[{ label: copy.language, name: "text", value: language, change: setLanguage }, { label: copy.voice, name: "voice", value: voice, change: setVoice }].map(group => <fieldset key={group.name} className="account-init-fieldset">
      <legend>{group.label}</legend><div className="account-init-segments">
        {LOCALES.map(locale => <label key={locale.value} data-selected={group.value === locale.value}>
          <input type="radio" name={`${name}-${group.name}`} value={locale.value} checked={group.value === locale.value} onChange={() => group.change(locale.value)} /><span>{locale.label}</span>
        </label>)}
      </div>
    </fieldset>)}
  </div>;
}
