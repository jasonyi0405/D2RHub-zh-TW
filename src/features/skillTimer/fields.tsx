import { useEffect, useState } from "react";
import type { AccountMeta } from "../../store/types";
import { fill } from "../tzBar/tzBar";
import { MAIN_WINDOW, type SkillTimerCopy } from "./skillTimer";

/** Accounts D2RHub knows, and those only the settings still mention. */
export function accountChoices(accounts: readonly AccountMeta[], mentioned: readonly string[], copy: SkillTimerCopy) {
  const known = [...accounts]
    .sort((a, b) => a.order - b.order)
    .map(account => ({ id: account.id, name: account.display_name }));
  const missing = [...new Set(mentioned)]
    .filter(id => id && id !== MAIN_WINDOW && !known.some(account => account.id === id))
    .map(id => ({ id, name: fill(copy.unknownAccount, { id }) }));
  return [...known, ...missing];
}

export function AccountChecks({ label, help, choices, checked, onChange }: {
  label: string; help: string; choices: readonly { id: string; name: string }[]; checked: readonly string[];
  onChange: (checked: string[]) => void;
}) {
  return <fieldset className="skill-timer-used-by">
    <legend>{label}</legend>
    <p className="tz-bar-note">{help}</p>
    <div>
      {choices.map(({ id, name }) => <label key={id}>
        <input type="checkbox" checked={checked.includes(id)}
          onChange={event => onChange(event.target.checked ? [...checked, id] : checked.filter(other => other !== id))} />
        <span>{name}</span>
      </label>)}
    </div>
  </fieldset>;
}

/** A whole number. Typing applies when it is finished, the arrows at once. */
export function NumberField({ label, value, min, max, onChange }: {
  label: string; value: number; min: number; max: number; onChange: (value: number) => void;
}) {
  const [text, setText] = useState(String(value));
  useEffect(() => setText(String(value)), [value]);
  const apply = (wanted: string) => {
    const number = Number(wanted);
    if (wanted.trim() === "" || !Number.isFinite(number)) return setText(String(value));
    const next = Math.min(max, Math.max(min, Math.round(number)));
    setText(String(next));
    if (next !== value) onChange(next);
  };
  return <input type="number" className="settings-input skill-timer-number" aria-label={label} min={min} max={max} value={text}
    onChange={event => {
      setText(event.target.value);
      if (!(event.nativeEvent as InputEvent).inputType) apply(event.target.value);
    }}
    onBlur={() => apply(text)}
    onKeyDown={event => { if (event.key === "Enter") { event.preventDefault(); apply(text); } }} />;
}

export function WindowSelect({ label, value, accounts, copy, onChange }: {
  label: string; value: string; accounts: readonly AccountMeta[]; copy: SkillTimerCopy; onChange: (value: string) => void;
}) {
  return <select className="settings-input" aria-label={label} value={value} onChange={event => onChange(event.target.value)}>
    <option value="">{copy.allWindows}</option>
    <option value={MAIN_WINDOW}>{copy.mainAccount}</option>
    {accountChoices(accounts, [value], copy).map(account => <option key={account.id} value={account.id}>{account.name}</option>)}
  </select>;
}
