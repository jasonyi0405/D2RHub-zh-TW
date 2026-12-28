import { useEffect, useId, useMemo, useRef, useState, type ReactNode } from "react";
import { Database, Eye, LayoutList, MonitorUp, Palette, BellRing, ExternalLink } from "lucide-react";
import { Button } from "../../../components/ui/Button";
import { RangeSlider } from "../../../components/ui/RangeSlider";
import { Toggle } from "../../../components/ui/Toggle";
import {
  TZ_BAR_COPY,
  TZ_BAR_DEFAULT_COLORS,
  TZ_BAR_FONT_SIZES,
  TZ_BAR_ORDERS,
  fetchErrorText,
  fill,
  orderLabel,
  originText,
  tokenProblemText,
  tzBarGateway,
  type TzBarColor,
  type TzBarCopy,
  type TzBarOptions,
  type TzBarSettings,
  type TzTokenTest,
} from "../../tzBar/tzBar";
import { useTzBar } from "../../tzBar/useTzBar";
import { normalizeSettingsLanguage } from "../settingsRegistry";
import "../tzBar.css";

/** Every change applies to the bar at once; there is no draft to save. */
export function TzBarPanel({ language }: { language?: string | null }) {
  const locale = normalizeSettingsLanguage(language);
  const copy = TZ_BAR_COPY[locale];
  const id = useId();
  const { state, error, change, act } = useTzBar();
  const [options, setOptions] = useState<TzBarOptions | null>(null);
  const [notice, setNotice] = useState("");
  const settings = state?.settings;

  // The bar also shows behind D2RHub while this page is open.
  useEffect(() => {
    void tzBarGateway.setPreview(true).catch(() => {});
    return () => { void tzBarGateway.setPreview(false).catch(() => {}); };
  }, []);
  // Font names and voices depend on the language; game windows come and go.
  useEffect(() => {
    let active = true;
    const load = () => tzBarGateway.options().then(next => { if (active && next) setOptions(next); }, () => {});
    void load();
    window.addEventListener("focus", load);
    return () => { active = false; window.removeEventListener("focus", load); };
  }, [locale]);

  if (!state || !settings) {
    return <div className="settings-content-grid">
      <div className="spatial-panel p-3 text-sm text-text-muted" role={error ? "alert" : "status"}>{error ?? "…"}</div>
    </div>;
  }
  const off = !settings.enabled;
  const color = (field: TzBarColor, label: string, help?: string) => (
    <Row label={label} help={help}>
      <input type="color" className="tz-bar-color" aria-label={label} disabled={off} value={settings[field].toLowerCase()}
        onChange={event => void change({ [field]: event.target.value.toUpperCase() })} />
      <Button size="sm" variant="ghost" aria-label={`${copy.restore} ${label}`}
        disabled={off || settings[field] === TZ_BAR_DEFAULT_COLORS[field]}
        onClick={() => void change({ [field]: TZ_BAR_DEFAULT_COLORS[field] })}>{copy.restore}</Button>
    </Row>
  );
  const toggle = (field: "show_current" | "show_progress" | "bold" | "follow_window_size" | "remind_favorites", label: string, help?: string) => (
    <Row label={label} help={help}>
      <Toggle checked={settings[field]} ariaLabel={label} disabled={off} onChange={value => void change({ [field]: value })} />
    </Row>
  );
  const windows = options?.windows ?? [];
  const missingWindow = settings.target_window && !windows.includes(settings.target_window);
  const missingFont = settings.font_family && options && !options.fonts.some(font => font.family === settings.font_family);

  return (
    <>
    <div className="settings-content-grid tz-bar-settings" data-i18n-skip="true">
      <section className="spatial-panel tz-bar-section tz-bar-main">
        <Row label={copy.enable} help={copy.enableHelp}>
          <Toggle checked={settings.enabled} ariaLabel={copy.enable} onChange={enabled => void change({ enabled })} />
        </Row>
      </section>

      <Section icon={<LayoutList size={16} />} title={copy.content}>
        {toggle("show_current", copy.showCurrent)}
        <Choice name={`${id}-layout`} label={copy.layout} disabled={off} value={settings.layout}
          options={[["horizontal", copy.horizontal], ["vertical", copy.vertical]]}
          onChange={layout => void change({ layout })} />
        <Row label={copy.order}>
          <select className="settings-input" aria-label={copy.order} disabled={off} value={settings.order}
            onChange={event => void change({ order: event.target.value as TzBarSettings["order"] })}>
            {TZ_BAR_ORDERS.map(order => <option key={order} value={order}>{orderLabel(order, copy)}</option>)}
          </select>
        </Row>
        {toggle("show_progress", copy.showProgress)}
        <Choice name={`${id}-progress`} label={copy.progressPlace} disabled={off || !settings.show_progress}
          value={settings.progress_place} options={[["top", copy.top], ["bottom", copy.bottom]]}
          onChange={progress_place => void change({ progress_place })} />
      </Section>

      <Section icon={<Palette size={16} />} title={copy.appearance}>
        <Row label={copy.fontSize}>
          <select className="settings-input" aria-label={copy.fontSize} disabled={off} value={settings.font_size}
            onChange={event => void change({ font_size: Number(event.target.value) })}>
            {TZ_BAR_FONT_SIZES.map(size => <option key={size} value={size}>{size}</option>)}
          </select>
        </Row>
        {toggle("follow_window_size", copy.followWindow, copy.followWindowHelp)}
        {toggle("bold", copy.bold)}
        <Row label={copy.font}>
          <select className="settings-input" aria-label={copy.font} disabled={off} value={settings.font_family}
            onChange={event => void change({ font_family: event.target.value })}>
            <option value="">{copy.systemFont}</option>
            {missingFont && <option value={settings.font_family}>{settings.font_family}</option>}
            {options?.fonts.map(font => <option key={font.family} value={font.family}>{font.label}</option>)}
          </select>
        </Row>
        {color("current_color", copy.currentColor)}
        {color("next_color", copy.nextColor)}
        {color("time_color", copy.timeColor, copy.timeColorHelp)}
        <Percent label={copy.opacity} disabled={off} value={settings.background_opacity}
          onChange={background_opacity => void change({ background_opacity })} />
      </Section>

      <Section icon={<MonitorUp size={16} />} title={copy.placement}>
        <Row label={copy.target}>
          <select className="settings-input" aria-label={copy.target} disabled={off} value={settings.target_window}
            onChange={event => void change({ target_window: event.target.value })}>
            <option value="">{copy.allWindows}</option>
            {missingWindow && <option value={settings.target_window}>{fill(copy.notOpen, { name: settings.target_window })}</option>}
            {windows.map(title => <option key={title} value={title}>{title}</option>)}
          </select>
        </Row>
        <Row label={copy.lock} help={copy.lockHelp}>
          <Toggle checked={!state.unlocked} ariaLabel={copy.lock} disabled={off}
            onChange={locked => void act(() => tzBarGateway.setUnlocked(!locked))} />
        </Row>
        <Row label="">
          <Button size="sm" disabled={off} onClick={() => {
            void act(tzBarGateway.resetPosition).then(done => { if (done) setNotice(copy.resetDone); });
          }}>{copy.resetPosition}</Button>
        </Row>
        {notice && <p className="tz-bar-note" role="status">{notice}</p>}
      </Section>

      <Section icon={<Database size={16} />} title={copy.data}>
        <Row label={copy.source}>
          <select className="settings-input" aria-label={copy.source} disabled={off} value={settings.source}
            onChange={event => void change({ source: event.target.value as TzBarSettings["source"] })}>
            <option value="auto">{copy.sourceAuto}</option>
            <option value="cn">{copy.sourceCn}</option>
            <option value="international">{copy.sourceInternational}</option>
          </select>
        </Row>
        <p className="tz-bar-note" role="status">
          {off ? copy.off : state.origin && state.updated_at
            ? <>{fill(copy.usingSource, { source: originText(state.origin, copy) })}<br />
              {fill(copy.updatedAt, { time: new Date(state.updated_at * 1000).toLocaleString(locale) })}</>
            : copy.notUpdated}
        </p>
        {!off && state.error && <p className="tz-bar-note">{fetchErrorText(state.error, copy)}</p>}
        {state.international && <TokenField copy={copy} disabled={off}
          problem={off ? null : state.token_problem}
          onSave={token => act(() => tzBarGateway.saveToken(token))} />}
      </Section>

      <Section icon={<BellRing size={16} />} title={copy.reminders} wide>
        {toggle("remind_favorites", copy.remind, copy.remindHelp)}
        <Row label={copy.speak} help={options && !options.voice_available ? copy.noVoice : copy.speakHelp}>
          <Toggle checked={settings.speak_favorites && options?.voice_available !== false} ariaLabel={copy.speak}
            disabled={off || !settings.remind_favorites || !options?.voice_available}
            onChange={speak_favorites => void change({ speak_favorites })} />
        </Row>
        <Percent label={copy.volume} value={settings.voice_volume}
          disabled={off || !settings.speak_favorites || !options?.voice_available}
          onChange={voice_volume => void change({ voice_volume })}>
          <Button size="sm" disabled={!options?.voice_available}
            onClick={() => void act(async () => {
              await tzBarGateway.testVoice(settings.voice_volume);
              return tzBarGateway.state();
            })}>{copy.test}</Button>
        </Percent>
        {options && <Favorites copy={copy} locale={locale} places={options.places} disabled={off}
          selected={settings.favorites} onChange={favorites => void change({ favorites })} />}
      </Section>
    </div>
    {error && <div className="tz-bar-error" role="alert">{error}</div>}
    </>
  );
}

function Section({ icon, title, wide, children }: { icon: ReactNode; title: string; wide?: boolean; children: ReactNode }) {
  const id = useId();
  return <section className="spatial-panel tz-bar-section" data-wide={wide || undefined} aria-labelledby={id}>
    <h3 id={id}><span aria-hidden="true">{icon}</span>{title}</h3>
    {children}
  </section>;
}

function Row({ label, help, children }: { label: string; help?: string; children: ReactNode }) {
  return <div className="tz-bar-row">
    <div>{label && <span>{label}</span>}{help && <p>{help}</p>}</div>
    <div className="tz-bar-control">{children}</div>
  </div>;
}

function Choice<T extends string>({ name, label, value, options, disabled, onChange }: {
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

function Percent({ label, value, disabled, onChange, children }: {
  label: string; value: number; disabled: boolean; onChange: (value: number) => void; children?: ReactNode;
}) {
  return <Row label={label}>
    <RangeSlider aria-label={label} min={0} max={100} value={value} disabled={disabled}
      onChange={event => onChange(Number(event.target.value))} />
    <output>{value}%</output>
    {children}
  </Row>;
}

/** The Token stays masked and is only ever sent to the back end. */
function TokenField({ copy, disabled, problem, onSave }: {
  copy: TzBarCopy; disabled: boolean; problem: "required" | "expired" | "invalid" | null;
  onSave: (token: string) => Promise<boolean>;
}) {
  const id = useId();
  const [saved, setSaved] = useState("");
  const [value, setValue] = useState("");
  const [visible, setVisible] = useState(false);
  const [testing, setTesting] = useState(false);
  const [result, setResult] = useState<TzTokenTest | null>(null);
  const edited = useRef(false);
  useEffect(() => {
    let active = true;
    tzBarGateway.token().then(token => {
      if (!active || typeof token !== "string") return;
      setSaved(token);
      if (!edited.current) setValue(token);
    }, () => {});
    return () => { active = false; };
  }, []);

  const save = async () => {
    const token = value.trim();
    if (token !== saved && await onSave(token)) setSaved(token);
    setValue(token);
  };
  const test = async () => {
    setTesting(true);
    setResult(null);
    try {
      setResult(await tzBarGateway.testToken(value));
    } catch {
      setResult({ origin: "public", token_problem: null, error: { code: "network" }, current: false });
    } finally {
      setTesting(false);
    }
  };
  const hold = (held: boolean) => () => setVisible(held);
  const good = result && !result.token_problem && !result.error;

  return <div className="tz-bar-token">
    <label htmlFor={id}>{copy.token}</label>
    <div>
      <input id={id} className="settings-input" type={visible ? "text" : "password"} autoComplete="off" spellCheck={false}
        disabled={disabled} placeholder={copy.tokenPlaceholder} value={value} aria-describedby={`${id}-state`}
        onChange={event => { edited.current = true; setValue(event.target.value); setResult(null); }}
        onKeyDown={event => { if (event.key === "Enter") { event.preventDefault(); void save(); } }} />
      <Button size="sm" variant="ghost" disabled={!value} aria-label={copy.showToken} title={copy.showToken}
        onPointerDown={hold(true)} onPointerUp={hold(false)} onPointerLeave={hold(false)} onBlur={hold(false)}
        onKeyDown={event => { if (event.key === " ") setVisible(true); }} onKeyUp={hold(false)}><Eye size={14} /></Button>
    </div>
    <div>
      <Button size="sm" variant="primary" disabled={disabled || value.trim() === saved} onClick={() => void save()}>{copy.save}</Button>
      <Button size="sm" loading={testing} disabled={testing} onClick={() => void test()}>{copy.test}</Button>
      <Button size="sm" variant="ghost" onClick={() => void tzBarGateway.openTokenPage()}><ExternalLink size={12} />{copy.getToken}</Button>
    </div>
    <div id={`${id}-state`}>
      {problem && <p className="tz-bar-problem" role="alert">{tokenProblemText(problem, copy)}</p>}
      {result && <p className={good && result.current ? "tz-bar-good" : "tz-bar-problem"} role="status">
        {result.token_problem ? tokenProblemText(result.token_problem, copy)
          : result.error ? fetchErrorText(result.error, copy)
            : result.current ? copy.testGood : copy.testStale}
      </p>}
    </div>
  </div>;
}

function Favorites({ copy, locale, places, selected, disabled, onChange }: {
  copy: TzBarCopy; locale: ReturnType<typeof normalizeSettingsLanguage>; places: TzBarOptions["places"];
  selected: string[]; disabled: boolean; onChange: (codes: string[]) => void;
}) {
  const [query, setQuery] = useState("");
  const chosen = useMemo(() => new Set(selected), [selected]);
  const isChosen = (codes: string[]) => codes.some(code => chosen.has(code));
  const wanted = query.trim().toLocaleLowerCase();
  const visible = places.filter(place => !wanted
    || Object.values(place.names).some(name => name.toLocaleLowerCase().includes(wanted)));
  return <fieldset className="tz-bar-favorites" disabled={disabled}>
    <legend>{copy.favorites}<small>{fill(copy.favoritesCount, { count: places.filter(place => isChosen(place.codes)).length })}</small></legend>
    <input className="settings-input" type="search" aria-label={copy.favoritesFilter} placeholder={copy.favoritesFilter}
      value={query} onChange={event => setQuery(event.target.value)} />
    <div className="tz-bar-places">
      {visible.map(place => <label key={place.codes[0]}>
        <input type="checkbox" checked={isChosen(place.codes)} onChange={event => onChange(event.target.checked
          ? [...selected, ...place.codes.filter(code => !chosen.has(code))]
          : selected.filter(code => !place.codes.includes(code)))} />
        <span>{place.names[locale]}</span>
      </label>)}
      {!visible.length && <p className="tz-bar-note">{copy.favoritesNone}</p>}
    </div>
  </fieldset>;
}
