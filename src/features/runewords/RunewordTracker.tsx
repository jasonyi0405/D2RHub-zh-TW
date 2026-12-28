import { memo, useCallback, useDeferredValue, useEffect, useMemo, useRef, useState, type SyntheticEvent } from "react";
import { Check, Download, Pin, Search, Star, Trash2, Upload, X } from "lucide-react";
import { Button } from "../../components/ui/Button";
import { Modal } from "../../components/ui/Modal";
import { showToast } from "../../components/ui/Toast";
import type { UiLanguage } from "../../localization/locale";
import { RUNEWORD_COPY, errorText, itemName, typeLabel, type RunewordCopy } from "./copy";
import {
  EMPTY_FILTER, RUNEWORDS, RUNEWORD_SORTS, RUNE_BY_NUMBER, WEAPON_FILTERS, categoryProgress, countRecipes, filterRunewords,
  linkedIds, maximumSockets, missingRunes, parseProgress, runeTier, sortRunewords, updateFilter,
  type AccountProgress, type CategoryProgress, type ImportedProgress, type RuneCounts, type Runeword, type RunewordFilter,
  type RunewordSort,
} from "./model";
import { magicProperties } from "./magicProperties";
import {
  addRunes, connectRunewordProgress, exportRunewordProgress, replaceCompletedRunewords, setRunewordsCompleted,
  setRunewordsWanted, setTrackerAlwaysOnTop, useRunewordProgress, type RunewordSnapshot, type TrackedAccount,
} from "./progressStore";
import { PROPERTY_TIP_ID, PropertyTip } from "./PropertyTip";
import { progressReport, reportFileName } from "./report";
import { RuneTable } from "./RuneTable";
import { searchRunewords } from "./search";
import "./runewords.css";

const SOCKETS = [2, 3, 4, 5, 6];
const NOTHING: AccountProgress = { completed: new Set(), wanted: new Set(), runes: {} };
const MAX_IMPORT_BYTES = 1024 * 1024;
const SELECTED_ACCOUNT = "d2rhub-runeword-account";

export function RunewordTracker({ language }: { language: UiLanguage }) {
  const copy = RUNEWORD_COPY[language];
  const { accounts, alwaysOnTop, error } = useRunewordProgress();
  const [selectedId, setSelectedId] = useState(() => localStorage.getItem(SELECTED_ACCOUNT));
  const account = accounts?.find((item) => item.id === selectedId) ?? accounts?.[0];
  const accountId = account?.id ?? "";
  const progress = account ?? NOTHING;
  const { completed, wanted, runes } = progress;
  const [connection, setConnection] = useState(0);
  const [filter, setFilter] = useState(EMPTY_FILTER);
  const [sort, setSort] = useState<RunewordSort>("default");
  // Offered once after a runeword is marked done while its runes were on hand.
  const [made, setMade] = useState<Runeword | null>(null);
  const [dialog, setDialog] = useState<"import" | "clear" | null>(null);
  // Kept while a dialog closes so its text does not change during the animation.
  const [incoming, setIncoming] = useState<ImportedProgress>({ ids: [], unknown: 0 });
  const [doneBefore, setDoneBefore] = useState(0);
  const [busy, setBusy] = useState(false);
  const fileInput = useRef<HTMLInputElement>(null);

  useEffect(() => connectRunewordProgress(), [connection]);

  const query = useDeferredValue(filter.query);
  const found = useMemo(() => searchRunewords(RUNEWORDS, query), [query]);
  const visible = useMemo(() => sortRunewords(filterRunewords(filter, progress, found), sort, progress.runes),
    [filter, found, progress, sort]);
  const categories = useMemo(() => categoryProgress(completed), [completed]);
  const change = (patch: Partial<RunewordFilter>) => setFilter((current) => updateFilter(current, patch));
  const filtered = JSON.stringify(filter) !== JSON.stringify(EMPTY_FILTER);

  const selectAccount = (id: string) => {
    setSelectedId(id);
    setMade(null);
    localStorage.setItem(SELECTED_ACCOUNT, id);
  };

  /** Runs one saved action; a failure leaves the displayed progress untouched. */
  const run = async (action: () => Promise<void>, failure: string) => {
    if (busy) return;
    setBusy(true);
    try {
      await action();
    } catch (reason) {
      showToast("error", `${failure}: ${errorText(reason, language)}`);
    } finally {
      setBusy(false);
    }
  };

  /** Reports a failure and resolves to whether the change was saved. */
  const save = useCallback(async (action: Promise<RunewordSnapshot>) => {
    try {
      await action;
      return true;
    } catch (reason) {
      showToast("error", `${copy.saveFailed}: ${errorText(reason, language)}`);
      return false;
    }
  }, [copy, language]);
  const toggle = useCallback(async (word: Runeword, done: boolean) => {
    if (await save(setRunewordsCompleted(accountId, linkedIds(word.id), done))) setMade(done ? word : null);
  }, [accountId, save]);
  const want = useCallback((word: Runeword, on: boolean) =>
    void save(setRunewordsWanted(accountId, linkedIds(word.id), on)), [accountId, save]);
  const spend = async (word: Runeword) => {
    const used: Record<number, number> = {};
    for (const rune of word.runes) used[rune] = (used[rune] ?? 0) - 1;
    if (await save(addRunes(accountId, used))) setMade(null);
  };

  const exportProgress = () => account && run(async () => {
    const now = new Date();
    const saved = await exportRunewordProgress(reportFileName(account, language, now), progressReport(account, language, now));
    if (saved) showToast("success", copy.exported);
  }, copy.exportFailed);

  const openDialog = (kind: "import" | "clear") => {
    setDoneBefore(countRecipes(completed));
    setDialog(kind);
  };
  const closeDialog = () => { if (!busy) setDialog(null); };

  const readImport = async (file: File | undefined) => {
    if (!file) return;
    const parsed = file.size <= MAX_IMPORT_BYTES ? parseProgress(await file.text().catch(() => "")) : null;
    if (!parsed) {
      showToast("error", copy.importInvalid);
      return;
    }
    setIncoming(parsed);
    openDialog("import");
  };

  const applyImport = (replace: boolean) => run(async () => {
    const result = await (replace
      ? replaceCompletedRunewords(accountId, incoming.ids)
      : setRunewordsCompleted(accountId, incoming.ids, true));
    setDialog(null);
    showToast("success", copy.imported(countRecipes(result.accounts.find((item) => item.id === accountId)?.completed ?? [])));
  }, copy.saveFailed);

  const clearProgress = () => run(async () => {
    await replaceCompletedRunewords(accountId, []);
    setDialog(null);
    showToast("success", copy.cleared);
  }, copy.saveFailed);

  if (!accounts) {
    return (
      <main className="runeword-tracker runeword-status" data-i18n-skip>
        {error ? <>
          <p role="alert">{copy.loadFailed}</p>
          <small>{errorText(error, language)}</small>
          <Button onClick={() => { useRunewordProgress.setState({ error: null }); setConnection((value) => value + 1); }}>{copy.retry}</Button>
        </> : <p role="status">{copy.loading}</p>}
      </main>
    );
  }
  if (!account) {
    return (
      <main className="runeword-tracker runeword-status" data-i18n-skip>
        <p>{copy.noAccounts}</p>
        <small>{copy.noAccountsHint}</small>
      </main>
    );
  }

  return (
    <div className="runeword-tracker" data-i18n-skip>
      <header className="runeword-top">
        <nav className="runeword-accounts" aria-label={copy.accounts}>
          {accounts.map((item) => (
            <AccountTab key={item.id} account={item} selected={item.id === accountId} copy={copy} onSelect={selectAccount} />
          ))}
        </nav>
        <div className="runeword-actions">
          <Button size="sm" aria-pressed={alwaysOnTop} title={copy.pinHint}
            onClick={() => void setTrackerAlwaysOnTop(!alwaysOnTop).catch((reason) => showToast("error", errorText(reason, language)))}>
            <Pin size={13} aria-hidden="true" />{copy.pin}
          </Button>
          <Button size="sm" disabled={busy} onClick={() => fileInput.current?.click()}>
            <Download size={13} aria-hidden="true" />{copy.import}
          </Button>
          <Button size="sm" disabled={busy} onClick={() => void exportProgress()}>
            <Upload size={13} aria-hidden="true" />{copy.export}
          </Button>
          <Button size="sm" variant="ghost" disabled={busy || completed.size === 0} onClick={() => openDialog("clear")}>
            <Trash2 size={13} aria-hidden="true" />{copy.clear}
          </Button>
          <input ref={fileInput} type="file" accept=".txt,.json" hidden aria-label={copy.importFile}
            onChange={(event) => {
              const file = event.target.files?.[0];
              void readImport(file);
              event.target.value = "";
            }} />
        </div>
      </header>

      <div className="runeword-body">
        <RuneTable accounts={accounts} account={account} selected={filter.rune} copy={copy} language={language}
          onSelect={(rune) => change({ rune: rune === filter.rune ? null : rune })}
          onAdd={(rune, count) => save(addRunes(accountId, { [rune]: count }))} />

        <main className="runeword-results">
          <div className="runeword-categories" role="group" aria-label={copy.itemType}>
            {categories.map((item) => (
              <CategoryTile key={item.category} progress={item} selected={item.category === filter.category} copy={copy}
                onSelect={(category) => change({ category })} />
            ))}
          </div>
          {filter.category === "weapons" && (
            <div className="runeword-weapons" role="group" aria-label={copy.weaponType}>
              <span aria-hidden="true">{copy.weaponType}</span>
              {(["all", ...WEAPON_FILTERS] as const).map((weapon) => (
                <button key={weapon} type="button" aria-pressed={weapon === filter.weapon} onClick={() => change({ weapon })}>
                  {weapon === "all" ? copy.category.all : copy.weapon[weapon]}
                </button>
              ))}
            </div>
          )}
          <div className="runeword-toolbar">
            <label className="runeword-search" title={copy.searchHint}>
              <Search size={14} aria-hidden="true" />
              <input type="search" value={filter.query} placeholder={copy.search} aria-label={copy.search}
                onChange={(event) => change({ query: event.target.value })} />
            </label>
            <div className="runeword-segments" role="group" aria-label={copy.completion}>
              {(["all", "undone", "done"] as const).map((status) => (
                <button key={status} type="button" aria-pressed={status === filter.status} onClick={() => change({ status })}>
                  {copy.status[status]}
                </button>
              ))}
            </div>
            <button type="button" className="runeword-chip" aria-pressed={filter.wanted} onClick={() => change({ wanted: !filter.wanted })}>
              <Star size={13} aria-hidden="true" />{copy.wantedFilter}
            </button>
            <button type="button" className="runeword-chip" aria-pressed={filter.craftable} onClick={() => change({ craftable: !filter.craftable })}>
              {copy.craftable}
            </button>
          </div>
          <div className="runeword-results-heading">
            <span role="status">{copy.shown(visible.length)}</span>
            {filter.rune !== null && (
              <button type="button" className="runeword-rune-filter" onClick={() => change({ rune: null })}>
                {itemName(RUNE_BY_NUMBER.get(filter.rune)!, language)} #{filter.rune}<X size={12} aria-hidden="true" />
              </button>
            )}
            {filtered && <button type="button" onClick={() => setFilter(EMPTY_FILTER)}>{copy.resetFilters}</button>}
            {made && missingRunes(made, runes).length === 0 && (
              <button type="button" onClick={() => void spend(made)}>{copy.spend(itemName(made, language))}</button>
            )}
            <div>
              <select aria-label={copy.socketCount} value={filter.sockets}
                onChange={(event) => change({ sockets: event.target.value === "all" ? "all" : Number(event.target.value) })}>
                <option value="all">{copy.anySockets}</option>
                {SOCKETS.filter((count) => count <= maximumSockets(filter)).map((count) => (
                  <option key={count} value={count}>{copy.sockets(count)}</option>
                ))}
              </select>
              <select aria-label={copy.ladderLimit} value={filter.ladder}
                onChange={(event) => change({ ladder: event.target.value as RunewordFilter["ladder"] })}>
                <option value="all">{copy.anyLadder}</option>
                <option value="ladder">{copy.ladder.ladder}</option>
                <option value="non-ladder">{copy.ladder["non-ladder"]}</option>
              </select>
              <select aria-label={copy.sort} value={sort} onChange={(event) => setSort(event.target.value as RunewordSort)}>
                {RUNEWORD_SORTS.map((item) => <option key={item} value={item}>{copy.sorts[item]}</option>)}
              </select>
            </div>
          </div>
          {visible.length === 0 ? (
            <p className="runeword-empty">
              {filter.wanted && wanted.size === 0 ? copy.noWanted
                : filter.craftable && Object.keys(runes).length === 0 ? copy.noOwned : copy.empty}
            </p>
          ) : (
            <RunewordGrid words={visible} progress={progress} found={found} highlighted={filter.rune}
              copy={copy} language={language} onToggle={toggle} onWant={want} />
          )}
        </main>
      </div>

      <Modal open={dialog === "import"} onClose={closeDialog} title={copy.importTitle(account.name)} titleIsLocalized
        footer={<div className="runeword-dialog-actions" data-i18n-skip>
          <Button variant="ghost" disabled={busy} onClick={closeDialog}>{copy.cancel}</Button>
          <Button disabled={busy} onClick={() => void applyImport(true)}>{copy.replace}</Button>
          <Button variant="primary" disabled={busy} onClick={() => void applyImport(false)}>{copy.merge}</Button>
        </div>}>
        <div className="runeword-dialog" data-i18n-skip>
          <p>{copy.importBody(countRecipes(incoming.ids), doneBefore)}</p>
          {incoming.unknown > 0 && <p>{copy.importUnknown(incoming.unknown)}</p>}
          <p>{copy.importMergeHint}</p>
        </div>
      </Modal>
      <Modal open={dialog === "clear"} onClose={closeDialog} title={copy.clearTitle(account.name)} titleIsLocalized
        footer={<div className="runeword-dialog-actions" data-i18n-skip>
          <Button variant="ghost" disabled={busy} onClick={closeDialog}>{copy.cancel}</Button>
          <Button variant="danger" disabled={busy} onClick={() => void clearProgress()}>{copy.confirmClear}</Button>
        </div>}>
        <p className="runeword-dialog" data-i18n-skip>{copy.clearBody(doneBefore)}</p>
      </Modal>
    </div>
  );
}

function AccountTab({ account, selected, copy, onSelect }: {
  account: TrackedAccount;
  selected: boolean;
  copy: RunewordCopy;
  onSelect: (id: string) => void;
}) {
  const [{ done, total }] = categoryProgress(account.completed);
  return (
    <button type="button" aria-pressed={selected} onClick={() => onSelect(account.id)}>
      <strong>{account.name}</strong>
      <span>{account.removed && `${copy.accountRemoved} · `}{done} / {total}</span>
    </button>
  );
}

function CategoryTile({ progress: { category, done, total }, selected, copy, onSelect }: {
  progress: CategoryProgress;
  selected: boolean;
  copy: RunewordCopy;
  onSelect: (category: CategoryProgress["category"]) => void;
}) {
  return (
    <button type="button" aria-pressed={selected} data-complete={done === total || undefined} onClick={() => onSelect(category)}>
      <span>{copy.category[category]}</span>
      <span><strong>{done}</strong> / {total}</span>
      <progress max={total} value={done} aria-hidden="true" />
    </button>
  );
}

/** One tooltip serves the whole list and follows the pointer or the keyboard focus. */
const RunewordGrid = memo(function RunewordGrid({ words, progress: { completed, wanted, runes }, found, ...card }: {
  words: Runeword[];
  progress: AccountProgress;
  found: ReadonlyMap<string, string>;
  highlighted: number | null;
  copy: RunewordCopy;
  language: UiLanguage;
  onToggle: (word: Runeword, done: boolean) => void;
  onWant: (word: Runeword, wanted: boolean) => void;
}) {
  const [tip, setTip] = useState<HTMLElement | null>(null);
  const word = tip && words.find((item) => item.id === tip.dataset.id);
  const show = (event: SyntheticEvent) => setTip((event.target as Element).closest<HTMLElement>(".runeword-card"));
  const hide = () => setTip(null);
  useEffect(() => {
    if (!tip) return;
    // Cards rendered off screen adjust the scroll offset without moving this one.
    const top = tip.getBoundingClientRect().top;
    const moved = () => { if (Math.abs(tip.getBoundingClientRect().top - top) > 1) hide(); };
    window.addEventListener("scroll", moved, true);
    window.addEventListener("resize", hide);
    return () => {
      window.removeEventListener("scroll", moved, true);
      window.removeEventListener("resize", hide);
    };
  }, [tip]);
  return <>
    <ul className="runeword-grid" onPointerOver={show} onPointerLeave={hide} onFocus={show} onBlur={hide}
      onKeyDown={(event) => { if (event.key === "Escape") hide(); }}>
      {words.map((item) => <RunewordCard key={item.id} word={item} done={completed.has(item.id)} wanted={wanted.has(item.id)}
        missing={missingList(item, runes)} matches={found.get(item.id) ?? ""} {...card} />)}
    </ul>
    {word && <PropertyTip word={word} card={tip} copy={card.copy} language={card.language} />}
  </>;
});

/** Text, so an unchanged card is not redrawn. Null while the account has no runes on hand. */
const missingList = (word: Runeword, runes: RuneCounts) =>
  Object.keys(runes).length > 0 ? missingRunes(word, runes).join() : null;
const numbers = (list: string) => list ? list.split(",").map(Number) : [];

/** Memoized: typing or opening a dialog should not redraw every recipe. */
const RunewordCard = memo(function RunewordCard({ word, done, wanted, missing, matches, highlighted, copy, language, onToggle, onWant }: {
  word: Runeword;
  done: boolean;
  wanted: boolean;
  missing: string | null;
  /** Property lines that the search found. */
  matches: string;
  highlighted: number | null;
  copy: RunewordCopy;
  language: UiLanguage;
  onToggle: (word: Runeword, done: boolean) => void;
  onWant: (word: Runeword, wanted: boolean) => void;
}) {
  const name = itemName(word, language);
  const lacking = numbers(missing ?? "").map((rune) => itemName(RUNE_BY_NUMBER.get(rune)!, language));
  return (
    <li className="runeword-card" data-id={word.id} data-done={done || undefined}>
      <h3>
        <button type="button" aria-pressed={done} aria-describedby={PROPERTY_TIP_ID}
          aria-label={done ? copy.unmark(name) : copy.mark(name)} onClick={() => onToggle(word, !done)}>
          <span>{name}{language !== "en-US" && <small lang="en">{word.en}</small>}</span>
          <span className="runeword-check" aria-hidden="true">{done && <Check size={14} strokeWidth={3} />}</span>
        </button>
      </h3>
      <button type="button" className="runeword-star" aria-pressed={wanted} aria-label={wanted ? copy.unwant(name) : copy.want(name)}
        onClick={() => onWant(word, !wanted)}>
        <Star size={16} aria-hidden="true" />
      </button>
      <ol>
        {word.runes.map((number, index) => (
          <li key={index} className="runeword-rune" data-tier={runeTier(number)} data-highlighted={number === highlighted || undefined}>
            {itemName(RUNE_BY_NUMBER.get(number)!, language)}<small>{number}</small>
          </li>
        ))}
      </ol>
      {matches && (
        <ul>{numbers(matches).map((line) => <li key={line}>{magicProperties(word.id, language)[line].join("")}</li>)}</ul>
      )}
      {missing !== null && (lacking.length === 0
        ? <strong className="runeword-craftable">{copy.craftable}</strong>
        : !done && <strong>{copy.missing(lacking.length, lacking.join(language === "en-US" ? ", " : "、"))}</strong>)}
      <p>
        <span>{copy.sockets(word.sockets)}</span>
        <span>{typeLabel(word, copy)}</span>
        <span>{copy.level(word.level)}</span>
        {word.ladder !== "any" && <span className="runeword-ladder">{copy.ladder[word.ladder]}</span>}
        {linkedIds(word.id).length > 1 && <span title={copy.linked}>{copy.shared}</span>}
      </p>
    </li>
  );
});
