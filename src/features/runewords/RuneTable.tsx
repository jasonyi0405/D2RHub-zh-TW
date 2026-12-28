import { useMemo, useState } from "react";
import type { UiLanguage } from "../../localization/locale";
import { itemName, type RunewordCopy } from "./copy";
import { COUNTED_RUNEWORDS, RUNE_TIERS, runeNeeds, runeTier, type Rune } from "./model";
import type { TrackedAccount } from "./progressStore";

type Table = "needed" | "everyone" | "owned";
const MAX_COUNT = 999;

/** Counts missing runes, filters recipes by rune and records the runes on hand. */
export function RuneTable({ accounts, account, selected, copy, language, onSelect, onAdd }: {
  accounts: readonly TrackedAccount[];
  account: TrackedAccount;
  selected: number | null;
  copy: RunewordCopy;
  language: UiLanguage;
  onSelect: (rune: number) => void;
  /** Resolves to false when the change was not saved. */
  onAdd: (rune: number, count: number) => Promise<boolean>;
}) {
  // Only matters in a narrow window, where the table starts folded.
  const [open, setOpen] = useState(false);
  const [table, setTable] = useState<Table>("needed");
  const [wantedOnly, setWantedOnly] = useState(false);
  const everyone = table === "everyone";
  const needs = useMemo(
    () => runeNeeds(everyone ? accounts.filter((item) => !item.removed) : [account], wantedOnly),
    [accounts, account, everyone, wantedOnly],
  );
  const owned = table === "owned";
  const total = needs.reduce((sum, item) => sum + (owned ? item.owned : item.missing), 0);
  const deducted = !owned && needs.some((item) => item.needed > 0 && item.owned > 0);
  const complete = !everyone && !wantedOnly && COUNTED_RUNEWORDS.every((word) => account.completed.has(word.id));
  return (
    <aside className="runeword-needed" data-open={open || undefined} aria-label={copy.runeTable}>
      <h2>
        <button type="button" aria-expanded={open} onClick={() => setOpen(!open)}>
          {owned ? copy.ownedRunes : everyone ? copy.everyoneNeeded : copy.neededRunes}
          <small>{total > 0 || owned ? copy.runeTotal(total) : complete ? copy.allDone : copy.nothingNeeded}</small>
        </button>
      </h2>
      <div>
        <div className="runeword-segments" role="group" aria-label={copy.runeTable}>
          {(["needed", "everyone", "owned"] as const).map((item) => (
            <button key={item} type="button" aria-pressed={item === table} onClick={() => setTable(item)}>{copy.runeTables[item]}</button>
          ))}
        </div>
        {!owned && (
          <label>
            <input type="checkbox" checked={wantedOnly} onChange={(event) => setWantedOnly(event.target.checked)} />{copy.wantedOnly}
          </label>
        )}
        <p>{owned ? copy.ownedHint : copy.runeHint}</p>
        {deducted && <p>{copy.runesDeducted}</p>}
        {RUNE_TIERS.map((tier) => (
          <section key={tier} aria-label={copy.tier[tier]}>
            <h3>{copy.tier[tier]}</h3>
            {needs.filter((item) => runeTier(item.rune.number) === tier).reverse().map((item) => {
              const { rune, needed, missing } = item;
              const name = itemName(rune, language);
              if (owned) return <OwnedRune key={rune.number} rune={rune} name={name} count={item.owned} copy={copy} onAdd={onAdd} />;
              const details = [
                ...(item.owned > 0 ? [copy.runeBreakdown(needed, item.owned)] : []),
                ...(everyone ? item.accounts.map((entry) => `${entry.name} ${entry.needed}`) : []),
              ];
              return (
                <button key={rune.number} type="button" aria-pressed={rune.number === selected} data-none={missing === 0 || undefined}
                  title={details.join("\n") || undefined} aria-label={copy.runeNeeded(name, missing)} onClick={() => onSelect(rune.number)}>
                  <span className="runeword-rune" data-tier={tier}>{name}<small>{rune.number}</small></span>
                  <span>{missing}</span>
                </button>
              );
            })}
          </section>
        ))}
      </div>
    </aside>
  );
}

function OwnedRune({ rune, name, count, copy, onAdd }: {
  rune: Rune;
  name: string;
  count: number;
  copy: RunewordCopy;
  /** Resolves to false when the change was not saved. */
  onAdd: (rune: number, count: number) => Promise<boolean>;
}) {
  const enter = (field: HTMLInputElement) => {
    const show = (value: number) => { field.value = value ? String(value) : ""; };
    const entered = field.validity.badInput ? count : Math.min(MAX_COUNT, Math.max(0, Math.floor(Number(field.value))));
    show(entered);
    if (entered !== count) void onAdd(rune.number, entered - count).then((saved) => { if (!saved) show(count); });
  };
  return (
    <div>
      <button type="button" aria-label={copy.addRune(name, count)} onClick={() => void onAdd(rune.number, 1)}
        onContextMenu={(event) => {
          event.preventDefault();
          void onAdd(rune.number, -1);
        }}>
        <span className="runeword-rune" data-tier={runeTier(rune.number)}>{name}<small>{rune.number}</small></span>
      </button>
      <input key={count} type="number" min={0} max={MAX_COUNT} placeholder="0" defaultValue={count || undefined}
        aria-label={copy.runeCount(name)} onBlur={(event) => enter(event.currentTarget)}
        onKeyDown={(event) => { if (event.key === "Enter") event.currentTarget.blur(); }} />
    </div>
  );
}
