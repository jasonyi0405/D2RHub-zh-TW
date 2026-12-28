import { useId, useState } from "react";
import { Copy, Pencil, Plus, Trash2 } from "lucide-react";
import { Button } from "../../components/ui/Button";
import { Modal } from "../../components/ui/Modal";
import type { UiLanguage } from "../../localization/locale";
import type { AccountMeta } from "../../store/types";
import { fill } from "../tzBar/tzBar";
import { CLASSES, className, nameOf } from "./catalog";
import { accountChoices } from "./fields";
import {
  copyProfile, newProfile, profileInUse, usableProfiles,
  type SkillProfile, type SkillTimerCopy, type SkillTimerSettings,
} from "./skillTimer";

interface ProfileListProps {
  settings: SkillTimerSettings;
  /** Sorted by name. */
  profiles: SkillProfile[];
  selected: SkillProfile | undefined;
  accounts: readonly AccountMeta[];
  language: UiLanguage;
  copy: SkillTimerCopy;
  onSelect: (id: string) => void;
  onUse: (account: string, profile: string) => void;
  /** `select` is the profile to go on editing. */
  onChange: (profiles: SkillProfile[], select?: string) => void;
}

type Dialog = "add" | "rename" | "remove" | null;

export function ProfileList({ settings, profiles, selected, accounts, language, copy, onSelect, onUse, onChange }: ProfileListProps) {
  const [dialog, setDialog] = useState<Dialog>(null);
  const names = profiles.map(profile => profile.name);
  const add = (profile: SkillProfile) => onChange([...profiles, profile], profile.id);
  const close = () => setDialog(null);
  return <div className="skill-timer-profiles">
    <AccountProfiles settings={settings} accounts={accounts} copy={copy} onUse={onUse} />
    <h4>{copy.profiles}</h4>
    {profiles.length > 0
      ? <ul>
        {profiles.map(profile => <li key={profile.id}>
          <button type="button" aria-pressed={profile === selected} onClick={() => onSelect(profile.id)}>
            <span>{profile.name}</span><small>{className(profile.class, language)}</small>
          </button>
        </li>)}
      </ul>
      : <p className="tz-bar-note">{copy.noProfiles}</p>}
    <div className="skill-timer-profile-actions">
      <Button size="sm" variant={profiles.length ? "secondary" : "primary"} onClick={() => setDialog("add")}><Plus size={13} />{copy.add}</Button>
      <Button size="sm" disabled={!selected} onClick={() => selected && add(copyProfile(selected, names))}><Copy size={13} />{copy.copy}</Button>
      <Button size="sm" disabled={!selected} onClick={() => setDialog("rename")}><Pencil size={13} />{copy.rename}</Button>
      <Button size="sm" disabled={!selected} onClick={() => setDialog("remove")}><Trash2 size={13} />{copy.remove}</Button>
    </div>
    {dialog === "add" && <ProfileDialog copy={copy} language={language} taken={names} onClose={close}
      onDone={(name, classId) => { close(); add(newProfile(name, classId)); }} />}
    {dialog === "rename" && selected && <ProfileDialog copy={copy} language={language} renamed={selected}
      taken={names.filter(name => name !== selected.name)} onClose={close}
      onDone={name => { close(); onChange(profiles.map(profile => profile === selected ? { ...profile, name } : profile)); }} />}
    {dialog === "remove" && selected && <Modal open onClose={close} title={copy.removeProfile} titleIsLocalized
      footer={<div className="flex gap-2" data-i18n-skip="true">
        <Button onClick={close}>{copy.cancel}</Button>
        <Button variant="danger" onClick={() => { close(); onChange(profiles.filter(profile => profile !== selected)); }}>{copy.remove}</Button>
      </div>}>
      <p className="text-sm text-text-secondary" data-i18n-skip="true">
        {fill(copy.removeQuestion, { name: selected.name, count: selected.skills.length })}</p>
    </Modal>}
  </div>;
}

/** The same record PageUp and PageDown change in the game. */
function AccountProfiles({ settings, accounts, copy, onUse }: Pick<ProfileListProps, "settings" | "accounts" | "copy" | "onUse">) {
  const rows = settings.per_account
    ? [...accountChoices(accounts, [], copy), { id: "", name: copy.otherWindows }]
    : [{ id: "", name: copy.everyWindow }];
  return <fieldset className="skill-timer-accounts">
    <legend>{copy.accountsUse}</legend>
    {rows.map(({ id, name }) => {
      const usable = usableProfiles(settings, id);
      return <label key={id}>
        <span>{name}</span>
        <select className="settings-input" value={profileInUse(settings, id)?.id ?? ""} disabled={!usable.length}
          onChange={event => onUse(id, event.target.value)}>
          {!usable.length && <option value="">{copy.noneUsable}</option>}
          {usable.map(profile => <option key={profile.id} value={profile.id}>{profile.name}</option>)}
        </select>
      </label>;
    })}
  </fieldset>;
}

/** Adds a profile, or renames one. Mounted while it is open. */
function ProfileDialog({ copy, language, renamed, taken, onClose, onDone }: {
  copy: SkillTimerCopy; language: UiLanguage; renamed?: SkillProfile; taken: string[];
  onClose: () => void; onDone: (name: string, classId: string) => void;
}) {
  const id = useId();
  const [name, setName] = useState(renamed?.name ?? "");
  const [classId, setClassId] = useState(renamed?.class ?? CLASSES[0].id);
  const wanted = name.trim();
  const isTaken = taken.includes(wanted);
  return <Modal open onClose={onClose} title={renamed ? copy.renameProfile : copy.addProfile} titleIsLocalized
    footer={<div className="flex gap-2" data-i18n-skip="true">
      <Button onClick={onClose}>{copy.cancel}</Button>
      <Button variant="primary" type="submit" form={id} disabled={!wanted || isTaken}>{copy.confirm}</Button>
    </div>}>
    <form id={id} className="skill-timer-dialog" data-i18n-skip="true"
      onSubmit={event => { event.preventDefault(); if (wanted && !isTaken) onDone(wanted, classId); }}>
      <label>{copy.profileName}
        <input className="settings-input" autoFocus maxLength={40} value={name} onChange={event => setName(event.target.value)} />
      </label>
      {isTaken && <p className="skill-timer-warning" role="alert">{copy.nameTaken}</p>}
      {!renamed && <label>{copy.className}
        <select className="settings-input" value={classId} onChange={event => setClassId(event.target.value)}>
          {CLASSES.map(item => <option key={item.id} value={item.id}>{nameOf(item, language)}</option>)}
        </select>
      </label>}
    </form>
  </Modal>;
}
