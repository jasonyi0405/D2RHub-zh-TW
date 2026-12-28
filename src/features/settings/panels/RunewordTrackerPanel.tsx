import { useEffect, useState } from "react";
import { ExternalLink } from "lucide-react";
import { Button } from "../../../components/ui/Button";
import { showToast } from "../../../components/ui/Toast";
import { normalizeUiLanguage } from "../../../localization/locale";
import { RUNEWORD_COPY, errorText } from "../../runewords/copy";
import { categoryProgress } from "../../runewords/model";
import { connectRunewordProgress, openRunewordTracker, useRunewordProgress } from "../../runewords/progressStore";
import "../../runewords/runewords.css";

export function RunewordTrackerPanel({ language: appLanguage }: { language?: string | null }) {
  const language = normalizeUiLanguage(appLanguage);
  const copy = RUNEWORD_COPY[language];
  const { accounts, error } = useRunewordProgress();
  const [opening, setOpening] = useState(false);
  useEffect(() => connectRunewordProgress(), []);

  const open = async () => {
    setOpening(true);
    try {
      await openRunewordTracker();
    } catch (reason) {
      showToast("error", `${copy.openFailed}: ${errorText(reason, language)}`);
    } finally {
      setOpening(false);
    }
  };

  return (
    <section className="runeword-panel" aria-label={copy.title} data-i18n-skip>
      {!accounts ? (
        <p role={error ? "alert" : "status"}>{error ? `${copy.loadFailed}: ${errorText(error, language)}` : copy.loading}</p>
      ) : accounts.length === 0 ? <p>{copy.noAccounts}</p> : (
        <ul>
          {accounts.map((account) => {
            const [{ done, total }] = categoryProgress(account.completed);
            return (
              <li key={account.id}>
                <strong>{account.name}</strong>
                <span>{account.removed && `${copy.accountRemoved} · `}{done} / {total}</span>
                <progress max={total} value={done} aria-label={`${account.name}: ${copy.progress(done, total)}`} />
              </li>
            );
          })}
        </ul>
      )}
      <div>
        <Button variant="primary" loading={opening} onClick={() => void open()}>
          {!opening && <ExternalLink size={14} aria-hidden="true" />}{copy.open}
        </Button>
      </div>
      <small>{copy.importNote}</small>
      <small>{copy.credit}</small>
    </section>
  );
}
