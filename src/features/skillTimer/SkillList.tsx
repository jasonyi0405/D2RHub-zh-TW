import { useId, useState, type ReactNode } from "react";
import { ChevronDown, ChevronUp, FolderOpen, Pencil, Play, Plus, Trash2 } from "lucide-react";
import { Button } from "../../components/ui/Button";
import { Toggle } from "../../components/ui/Toggle";
import type { UiLanguage } from "../../localization/locale";
import type { AccountMeta } from "../../store/types";
import { Percent, Row } from "../settings/GamePanelControls";
import { fill } from "../tzBar/tzBar";
import { CLASSES, catalogSkill, nameOf, noteOf, skillName, SOUNDS } from "./catalog";
import { AccountChecks, accountChoices, NumberField, WindowSelect } from "./fields";
import { KeyField } from "./KeyField";
import { SkillPicker } from "./SkillPicker";
import {
  MAIN_WINDOW, newSkill, OWN_SOUND, shortcutText, skillTimerGateway, soundProblemText, withPicture,
  type SkillProfile, type SkillTimerCopy, type SoundProblem, type TimedSkill,
} from "./skillTimer";

interface Shared {
  accounts: readonly AccountMeta[];
  hasMainAccount: boolean;
  icons: Record<string, string>;
  language: UiLanguage;
  copy: SkillTimerCopy;
  /** What a key does already, in words. */
  conflictOf: (shortcut: string) => string | null;
}

interface SkillListProps extends Shared {
  profile: SkillProfile;
  perAccount: boolean;
  onChange: (changes: Partial<SkillProfile>) => void;
}

const GROUPS = [1, 2, 3, 4, 5];

/** One profile: what it is for, and its skills in the order of the game. */
export function SkillList({ profile, perAccount, onChange, ...shared }: SkillListProps) {
  const { accounts, icons, language, copy } = shared;
  const [opened, setOpened] = useState<string | null>(null);
  const [adding, setAdding] = useState(false);
  const { skills } = profile;
  const move = (index: number, by: number) => {
    const next = [...skills];
    next.splice(index + by, 0, ...next.splice(index, 1));
    onChange({ skills: next });
  };
  return <div className="skill-timer-skills">
    <Row label={copy.className}>
      <select className="settings-input" aria-label={copy.className} value={profile.class}
        onChange={event => onChange({ class: event.target.value })}>
        {CLASSES.map(item => <option key={item.id} value={item.id}>{nameOf(item, language)}</option>)}
      </select>
    </Row>
    <Row label={copy.perRow}>
      <NumberField label={copy.perRow} min={1} max={30} value={profile.per_row} onChange={per_row => onChange({ per_row })} />
    </Row>
    {perAccount && <AccountChecks label={copy.usedBy} help={copy.usedByHelp} checked={profile.accounts}
      choices={accountChoices(accounts, profile.accounts, copy)} onChange={accounts => onChange({ accounts })} />}

    <div className="skill-timer-skills-head">
      <h4>{copy.skills}</h4>
      <Button size="sm" variant="primary" onClick={() => setAdding(true)}><Plus size={13} />{copy.addSkill}</Button>
    </div>
    {skills.length === 0 && <p className="tz-bar-note">{copy.noSkills}</p>}
    <ul>
      {skills.map((skill, index) => {
        const name = skillName(skill.skill, language);
        const isOpen = opened === skill.id;
        const keys = [skill.key, skill.key2].filter(Boolean).map(key => shortcutText(key, copy)).join(" / ");
        const conflict = shared.conflictOf(skill.key) ?? shared.conflictOf(skill.key2);
        return <li key={skill.id} data-open={isOpen || undefined}>
          <div className="skill-timer-skill">
            <img src={icons[skill.skill]} alt="" width={36} height={36} />
            <div>
              <strong>{name}</strong>
              <span data-empty={!keys || undefined} data-warning={conflict ? true : undefined}>{keys || copy.noKey}</span>
            </div>
            <span title={copy.group}>{skill.group > 0 ? `G${skill.group}` : ""}</span>
            <span title={copy.seconds}>{fill(language === "en-US" ? "{count} s" : "{count} 秒", { count: skill.seconds })}</span>
            <div>
              <IconButton label={fill(copy.edit, { name })} pressed={isOpen} onClick={() => setOpened(isOpen ? null : skill.id)}><Pencil size={14} /></IconButton>
              <IconButton label={fill(copy.moveUp, { name })} disabled={index === 0} onClick={() => move(index, -1)}><ChevronUp size={15} /></IconButton>
              <IconButton label={fill(copy.moveDown, { name })} disabled={index === skills.length - 1} onClick={() => move(index, 1)}><ChevronDown size={15} /></IconButton>
              <IconButton label={fill(copy.removeSkill, { name })}
                onClick={() => onChange({ skills: skills.filter(other => other !== skill) })}><Trash2 size={14} /></IconButton>
            </div>
          </div>
          {isOpen && <SkillEditor {...shared} perAccount={perAccount} skill={skill} classId={profile.class} name={name}
            onChange={changes => onChange({ skills: skills.map(other => other === skill ? { ...skill, ...changes } : other) })} />}
        </li>;
      })}
    </ul>
    {adding && <SkillPicker mode="add" classId={profile.class} icons={icons} language={language} copy={copy}
      onClose={() => setAdding(false)}
      onChoose={chosen => { setAdding(false); onChange({ skills: [...skills, ...chosen.map(newSkill)] }); }} />}
  </div>;
}

function IconButton({ label, pressed, disabled, onClick, children }: {
  label: string; pressed?: boolean; disabled?: boolean; onClick: () => void; children: ReactNode;
}) {
  return <button type="button" className="skill-timer-icon-button" aria-label={label} title={label} aria-expanded={pressed}
    disabled={disabled} onClick={onClick}>{children}</button>;
}

interface SkillEditorProps extends Shared {
  skill: TimedSkill;
  classId: string;
  name: string;
  perAccount: boolean;
  onChange: (changes: Partial<TimedSkill>) => void;
}

function SkillEditor({ skill, classId, name, perAccount, accounts, hasMainAccount, icons, language, copy, conflictOf, onChange }: SkillEditorProps) {
  const [picking, setPicking] = useState(false);
  const known = catalogSkill(skill.skill);
  const varies = { fixed: "", level: copy.secondsByLevel, none: copy.secondsNone }[known?.varies ?? "fixed"];
  const note = known ? noteOf(known, language) : "";
  return <div className="skill-timer-editor" role="group" aria-label={name}>
    <Row label={copy.picture}>
      <img src={icons[skill.skill]} alt="" width={28} height={28} />
      <span>{name}</span>
      <Button size="sm" onClick={() => setPicking(true)}>{copy.change}</Button>
    </Row>
    <Row label={copy.firstKey}>
      <KeyField label={copy.firstKey} value={skill.key} copy={copy} conflict={conflictOf(skill.key)} onChange={key => onChange({ key })} />
    </Row>
    <Row label={copy.secondKey}>
      <KeyField label={copy.secondKey} value={skill.key2} copy={copy} conflict={conflictOf(skill.key2)} onChange={key2 => onChange({ key2 })} />
    </Row>
    <Row label={copy.seconds} help={[varies, note].filter(Boolean).join(language === "en-US" ? " " : "。")}>
      <NumberField label={copy.seconds} min={1} max={9999} value={skill.seconds} onChange={seconds => onChange({ seconds })} />
    </Row>
    <Row label={copy.warn} help={copy.warnHelp}>
      <NumberField label={copy.warn} min={0} max={9999} value={skill.warn} onChange={warn => onChange({ warn })} />
    </Row>
    <Row label={copy.group} help={copy.groupHelp}>
      <select className="settings-input" aria-label={copy.group} value={skill.group} onChange={event => onChange({ group: Number(event.target.value) })}>
        <option value={0}>{copy.noGroup}</option>
        {GROUPS.map(group => <option key={group} value={group}>G{group}</option>)}
      </select>
    </Row>
    <SoundFields skill={skill} language={language} copy={copy} onChange={onChange} />
    <Row label={copy.center} help={copy.centerHelp}>
      <Toggle checked={skill.center} ariaLabel={copy.center} onChange={center => onChange({ center })} />
    </Row>
    <Row label={copy.window} help={skill.window === MAIN_WINDOW && !hasMainAccount ? copy.noMainAccount : undefined}>
      <WindowSelect label={copy.window} value={skill.window} accounts={accounts} copy={copy} onChange={window => onChange({ window })} />
    </Row>
    {perAccount && <div>
      <AccountChecks label={copy.also} help={copy.alsoHelp} checked={skill.also}
        choices={[{ id: MAIN_WINDOW, name: copy.mainAccount }, ...accountChoices(accounts, skill.also, copy)]}
        onChange={also => onChange({ also })} />
      {skill.also.includes(MAIN_WINDOW) && !hasMainAccount && <p className="skill-timer-warning" role="status">{copy.noMainAccount}</p>}
    </div>}
    {picking && <SkillPicker mode="replace" classId={known?.class ?? classId} icons={icons} language={language} copy={copy}
      onClose={() => setPicking(false)}
      onChoose={([picture]) => { setPicking(false); onChange(withPicture(skill, picture)); }} />}
  </div>;
}

function SoundFields({ skill, language, copy, onChange }: Pick<SkillEditorProps, "skill" | "language" | "copy" | "onChange">) {
  const id = useId();
  const [problem, setProblem] = useState<SoundProblem | null>(null);
  const own = skill.sound === OWN_SOUND;
  const known = own || skill.sound === 0 || SOUNDS.some(sound => sound.id === skill.sound);
  const chooseFile = async () => {
    const sound_file = await skillTimerGateway.chooseSoundFile(copy.ownSound).catch(() => null);
    if (!sound_file) return;
    setProblem(null);
    onChange({ sound: OWN_SOUND, sound_file });
  };
  const choose = (sound: number) => {
    setProblem(null);
    if (sound === OWN_SOUND && !skill.sound_file) void chooseFile();
    else onChange({ sound });
  };
  const listen = async () => {
    setProblem(await skillTimerGateway.trySound(skill.sound, skill.sound_file, skill.volume).catch(() => "missing" as const));
  };
  return <>
    <Row label={copy.sound} help={copy.soundHelp}>
      <select className="settings-input" aria-label={copy.sound} aria-describedby={id} value={skill.sound} onChange={event => choose(Number(event.target.value))}>
        <option value={0}>{copy.noSound}</option>
        {SOUNDS.map(sound => <option key={sound.id} value={sound.id}>{nameOf(sound, language)}</option>)}
        {!known && <option value={skill.sound}>#{skill.sound}</option>}
        <option value={OWN_SOUND}>{copy.ownSound}</option>
      </select>
      <Button size="sm" disabled={skill.sound === 0} onClick={() => void listen()}><Play size={12} />{copy.tryIt}</Button>
    </Row>
    <div id={id} className="skill-timer-sound">
      {own && <div>
        <span title={skill.sound_file}>{skill.sound_file.split(/[\\/]/).pop()}</span>
        <Button size="sm" onClick={() => void chooseFile()}><FolderOpen size={13} />{copy.chooseFile}</Button>
      </div>}
      {problem && <p className="tz-bar-problem" role="alert">{soundProblemText(problem, copy)}</p>}
    </div>
    <Percent label={copy.volume} value={skill.volume} disabled={skill.sound === 0} onChange={volume => onChange({ volume })} />
  </>;
}
