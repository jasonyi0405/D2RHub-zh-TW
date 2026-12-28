import { useCallback, useEffect, useId, useMemo, useState } from "react";
import { Keyboard, ListOrdered, MonitorUp, Palette } from "lucide-react";
import { Button } from "../../../components/ui/Button";
import { RangeSlider } from "../../../components/ui/RangeSlider";
import { Toggle } from "../../../components/ui/Toggle";
import { useAccounts } from "../../../store/accounts";
import type { GlobalConfig } from "../../../store/types";
import { WindowSelect } from "../../skillTimer/fields";
import { KeyField, KeyList } from "../../skillTimer/KeyField";
import { ProfileList } from "../../skillTimer/ProfileList";
import { SkillList } from "../../skillTimer/SkillList";
import {
  DEFAULT_KEYS, MAIN_WINDOW, profileInUse, SKILL_TIMER_COPY, skillTimerGateway,
  type SkillProfile, type SkillTimerCorner, type SkillTimerCopy, type SkillTimerLook, type SkillTimerSettings,
} from "../../skillTimer/skillTimer";
import { useShortcutConflicts } from "../../skillTimer/useShortcutConflicts";
import { useSkillTimer } from "../../skillTimer/useSkillTimer";
import { Choice, Percent, Row, Section } from "../GamePanelControls";
import { normalizeSettingsLanguage } from "../settingsRegistry";
import "../skillTimer.css";

const FONT_SIZES = Array.from({ length: 29 }, (_, index) => index + 8);

/** One order for everybody, so that PageUp and PageDown follow the list. */
const BY_NAME = new Intl.Collator("zh-Hant", { numeric: true });
const sorted = (profiles: readonly SkillProfile[]) => [...profiles].sort((a, b) => BY_NAME.compare(a.name, b.name));

/** Every change applies to the panel at once; there is no draft to save. */
export function SkillTimerPanel({ config }: { config: GlobalConfig }) {
  const language = normalizeSettingsLanguage(config.app_language);
  const copy = SKILL_TIMER_COPY[language];
  const { state, error, change, act } = useSkillTimer();
  const accounts = useAccounts(store => store.accounts);
  const [icons, setIcons] = useState<Record<string, string>>({});
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const settings = state?.settings;
  const profiles = useMemo(() => sorted(settings?.profiles ?? []), [settings?.profiles]);
  const conflicts = useShortcutConflicts(config, settings, copy);

  useEffect(() => {
    let active = true;
    skillTimerGateway.icons().then(loaded => { if (active && loaded) setIcons(loaded); }, () => {});
    return () => { active = false; };
  }, []);

  const selected = !settings ? undefined
    : (settings.per_account ? profiles.find(profile => profile.id === selectedId) : undefined) ?? profileInUse(settings, "");
  // Behind D2RHub, the panel shows the profile being edited.
  const previewed = selected?.id ?? null;
  useEffect(() => { void skillTimerGateway.setPreview(previewed).catch(() => {}); }, [previewed]);
  useEffect(() => () => { void skillTimerGateway.setPreview(null).catch(() => {}); }, []);

  const use = useCallback((account: string, profile: string) =>
    act(() => skillTimerGateway.chooseProfile(account, profile)), [act]);

  if (!state || !settings) {
    return <div className="settings-content-grid">
      <div className="spatial-panel p-3 text-sm text-text-muted" role={error ? "alert" : "status"}>{error ?? "…"}</div>
    </div>;
  }
  const select = (id: string) => {
    setSelectedId(id);
    if (!settings.per_account) void use("", id);
  };
  const changeProfiles = (next: SkillProfile[], then?: string) => {
    void change({ profiles: sorted(next) }).then(done => { if (done && then) select(then); });
  };

  return <>
    <div className="settings-content-grid skill-timer-settings" data-i18n-skip="true">
      <section className="spatial-panel tz-bar-section tz-bar-main">
        <Row label={copy.enable} help={copy.enableHelp}>
          <Toggle checked={settings.enabled} ariaLabel={copy.enable} onChange={enabled => void change({ enabled })} />
        </Row>
      </section>
      <Section icon={<ListOrdered size={16} />} title={copy.profilesAndSkills} wide>
        <div className="skill-timer-columns">
          <ProfileList settings={settings} profiles={profiles} selected={selected} accounts={accounts} language={language} copy={copy}
            onSelect={select} onUse={(account, profile) => void use(account, profile)} onChange={changeProfiles} />
          {selected && <SkillList key={selected.id} profile={selected} perAccount={settings.per_account} accounts={accounts}
            hasMainAccount={state.has_main_account} icons={icons} language={language} copy={copy} conflictOf={conflicts.ofSkillKey}
            onChange={changes => changeProfiles(profiles.map(profile => profile === selected ? { ...selected, ...changes } : profile))} />}
        </div>
      </Section>
      <h3 className="skill-timer-heading">{copy.displayAndControl}</h3>
      <Appearance look={settings.look} copy={copy} onChange={look => void change({ look })} />
      <Section icon={<MonitorUp size={16} />} title={copy.placement}>
        <Placement settings={settings} unlocked={state.unlocked} hasMainAccount={state.has_main_account} accounts={accounts} copy={copy}
          onChange={changes => void change(changes)}
          onLock={locked => void act(() => skillTimerGateway.setUnlocked(!locked))}
          onReset={() => act(() => skillTimerGateway.resetPosition(selected?.id ?? ""))} />
      </Section>
      <Section icon={<Keyboard size={16} />} title={copy.keys} wide>
        {([["prev_key", copy.previousProfile], ["next_key", copy.nextProfile]] as const).map(([field, label]) => <Row key={field} label={label}>
          <KeyField label={label} value={settings[field]} copy={copy} initial={DEFAULT_KEYS[field]} conflict={conflicts.ofOwnKey(field)}
            onChange={key => void change({ [field]: key })} />
        </Row>)}
        <Row label={copy.clearTimers} help={copy.clearTimersHelp}>
          <KeyField label={copy.clearTimers} value={settings.clear_key} copy={copy} conflict={conflicts.ofOwnKey("clear_key")}
            onChange={clear_key => void change({ clear_key })} />
        </Row>
        <Row label={copy.ignoreBefore} help={copy.ignoreBeforeHelp}>
          <KeyList label={copy.ignoreBefore} values={settings.clear_ignore} copy={copy} onChange={clear_ignore => void change({ clear_ignore })} />
        </Row>
        <Row label={copy.clearOnLeave}>
          <Toggle checked={settings.clear_on_leave} ariaLabel={copy.clearOnLeave} onChange={clear_on_leave => void change({ clear_on_leave })} />
        </Row>
        <Row label={copy.looseModifiers} help={copy.looseModifiersHelp}>
          <Toggle checked={settings.loose_modifiers} ariaLabel={copy.looseModifiers} onChange={loose_modifiers => void change({ loose_modifiers })} />
        </Row>
        <p className="tz-bar-note">{copy.chatNote}</p>
      </Section>
    </div>
    {error && <div className="tz-bar-error" role="alert">{error}</div>}
  </>;
}

function Appearance({ look, copy, onChange }: {
  look: SkillTimerLook; copy: SkillTimerCopy; onChange: (changes: Partial<SkillTimerLook>) => void;
}) {
  const id = useId();
  const corners: [SkillTimerCorner, string][] = [
    ["tl", copy.topLeft], ["tr", copy.topRight], ["bl", copy.bottomLeft], ["br", copy.bottomRight],
  ];
  const text = (label: string, shown: "show_timer" | "show_key", font: "timer_font" | "key_font", corner: "timer_pos" | "key_pos") => <Row label={label}>
    <select className="settings-input" aria-label={`${label} ${copy.fontSize}`} title={copy.fontSize} disabled={!look[shown]} value={look[font]}
      onChange={event => onChange({ [font]: Number(event.target.value) })}>
      {FONT_SIZES.map(size => <option key={size} value={size}>{size}</option>)}
    </select>
    <select className="settings-input" aria-label={`${label} ${copy.corner}`} title={copy.corner} disabled={!look[shown]} value={look[corner]}
      onChange={event => onChange({ [corner]: event.target.value })}>
      {corners.map(([value, name]) => <option key={value} value={value}>{name}</option>)}
    </select>
    <Toggle checked={look[shown]} ariaLabel={label} onChange={value => onChange({ [shown]: value })} />
  </Row>;
  return <Section icon={<Palette size={16} />} title={copy.appearance}>
    <Row label={copy.icon}>
      <RangeSlider aria-label={copy.icon} min={40} max={140} step={10} value={look.icon}
        onChange={event => onChange({ icon: Number(event.target.value) })} />
      <output>{look.icon}</output>
    </Row>
    <Choice name={`${id}-effect`} label={copy.effect} disabled={false} value={look.effect}
      options={[["radial", copy.radial], ["bar", copy.bar], ["none", copy.none]]} onChange={effect => onChange({ effect })} />
    {text(copy.timerText, "show_timer", "timer_font", "timer_pos")}
    <Choice name={`${id}-format`} label={copy.format} disabled={!look.show_timer} value={look.minutes ? "minutes" : "seconds"}
      options={[["seconds", copy.asSeconds], ["minutes", copy.asMinutes]]} onChange={format => onChange({ minutes: format === "minutes" })} />
    {text(copy.keyText, "show_key", "key_font", "key_pos")}
    <Row label={copy.showName}>
      <Toggle checked={look.show_name} ariaLabel={copy.showName} onChange={show_name => onChange({ show_name })} />
    </Row>
    <Percent label={copy.background} disabled={false} value={look.background} onChange={background => onChange({ background })} />
  </Section>;
}

function Placement({ settings, unlocked, hasMainAccount, accounts, copy, onChange, onLock, onReset }: {
  settings: SkillTimerSettings; unlocked: boolean; hasMainAccount: boolean; copy: SkillTimerCopy;
  accounts: Parameters<typeof WindowSelect>[0]["accounts"];
  onChange: (changes: Partial<SkillTimerSettings>) => void; onLock: (locked: boolean) => void; onReset: () => Promise<boolean>;
}) {
  const [notice, setNotice] = useState("");
  const targetHelp = settings.target_window !== MAIN_WINDOW ? undefined
    : hasMainAccount ? copy.targetMainHelp : copy.noMainAccount;
  return <>
    <Row label={copy.target} help={targetHelp}>
      <WindowSelect label={copy.target} value={settings.target_window} accounts={accounts} copy={copy}
        onChange={target_window => onChange({ target_window })} />
    </Row>
    <Row label={copy.followScale} help={copy.followScaleHelp}>
      <Toggle checked={settings.follow_scale} ariaLabel={copy.followScale} onChange={follow_scale => onChange({ follow_scale })} />
    </Row>
    <Row label={copy.lock} help={settings.enabled ? copy.lockHelp : copy.lockOff}>
      <Toggle checked={!unlocked} ariaLabel={copy.lock} disabled={!settings.enabled} onChange={onLock} />
    </Row>
    <Row label={copy.perAccount} help={copy.perAccountHelp}>
      <Toggle checked={settings.per_account} ariaLabel={copy.perAccount} onChange={per_account => onChange({ per_account })} />
    </Row>
    <Row label={copy.positionBy}>
      <select className="settings-input" aria-label={copy.positionBy} value={settings.position_by}
        onChange={event => onChange({ position_by: event.target.value as SkillTimerSettings["position_by"] })}>
        <option value="shared">{copy.byShared}</option>
        <option value="profile">{copy.byProfile}</option>
        <option value="account">{copy.byAccount}</option>
      </select>
    </Row>
    <Row label="">
      <Button size="sm" onClick={() => void onReset().then(done => { if (done) setNotice(copy.resetDone); })}>{copy.resetPosition}</Button>
    </Row>
    {notice && <p className="tz-bar-note" role="status">{notice}</p>}
  </>;
}
