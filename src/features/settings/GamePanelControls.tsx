import { useId, type ReactNode } from "react";
import { RangeSlider } from "../../components/ui/RangeSlider";
import "./tzBar.css";

/** Rows shared by the pages of the panels shown on the game: TZ Bar and Skill Timers. */
export function Section({ icon, title, wide, children }: { icon: ReactNode; title: string; wide?: boolean; children: ReactNode }) {
  const id = useId();
  return <section className="spatial-panel tz-bar-section" data-wide={wide || undefined} aria-labelledby={id}>
    <h3 id={id}><span aria-hidden="true">{icon}</span>{title}</h3>
    {children}
  </section>;
}

export function Row({ label, help, children }: { label: string; help?: string; children: ReactNode }) {
  return <div className="tz-bar-row">
    <div>{label && <span>{label}</span>}{help && <p>{help}</p>}</div>
    <div className="tz-bar-control">{children}</div>
  </div>;
}

export function Choice<T extends string>({ name, label, value, options, disabled, onChange }: {
  name: string; label: string; value: T; options: [T, string][]; disabled: boolean; onChange: (value: T) => void;
}) {
  return <fieldset className="tz-bar-row tz-bar-choice" disabled={disabled}>
    <legend>{label}</legend>
    <div className="tz-bar-control">
      {options.map(([option, text]) => <label key={option} data-selected={value === option || undefined}>
        <input type="radio" name={name} value={option} checked={value === option} onChange={() => onChange(option)} />
        <span>{text}</span>
      </label>)}
    </div>
  </fieldset>;
}

export function Percent({ label, value, disabled, onChange, children }: {
  label: string; value: number; disabled: boolean; onChange: (value: number) => void; children?: ReactNode;
}) {
  return <Row label={label}>
    <RangeSlider aria-label={label} min={0} max={100} value={value} disabled={disabled}
      onChange={event => onChange(Number(event.target.value))} />
    <output>{value}%</output>
    {children}
  </Row>;
}
