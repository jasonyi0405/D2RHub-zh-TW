import { useState } from "react";
import { Button } from "../../components/ui/Button";
import { Modal } from "../../components/ui/Modal";
import type { UiLanguage } from "../../localization/locale";
import { fill } from "../tzBar/tzBar";
import { CLASSES, nameOf, skillSections } from "./catalog";
import type { SkillTimerCopy } from "./skillTimer";

interface SkillPickerProps {
  /** The class whose skills are listed first. */
  classId: string;
  /** Any number to add, or one picture instead of another. */
  mode: "add" | "replace";
  icons: Record<string, string>;
  language: UiLanguage;
  copy: SkillTimerCopy;
  onClose: () => void;
  onChoose: (skills: number[]) => void;
}

/** Mounted while it is open, so every opening starts afresh. */
export function SkillPicker({ classId, mode, icons, language, copy, onClose, onChoose }: SkillPickerProps) {
  const [shownClass, setShownClass] = useState(classId);
  const [chosen, setChosen] = useState<number[]>([]);
  const adding = mode === "add";
  const pick = (id: number) => {
    if (!adding) return onChoose([id]);
    setChosen(current => current.includes(id) ? current.filter(other => other !== id) : [...current, id]);
  };
  return <Modal open onClose={onClose} width="max-w-2xl" title={adding ? copy.addSkill : copy.choosePicture} titleIsLocalized
    footer={<div className="flex gap-2" data-i18n-skip="true">
      <Button onClick={onClose}>{copy.cancel}</Button>
      {adding && <Button variant="primary" disabled={!chosen.length} onClick={() => onChoose(chosen)}>
        {fill(copy.addChosen, { count: chosen.length })}</Button>}
    </div>}>
    <div className="skill-picker" data-i18n-skip="true">
      <label className="skill-picker-class">{copy.className}
        <select className="settings-input" value={shownClass} onChange={event => setShownClass(event.target.value)}>
          {CLASSES.map(item => <option key={item.id} value={item.id}>{nameOf(item, language)}</option>)}
        </select>
      </label>
      <div className="skill-picker-sections">
        {skillSections(shownClass, language).map(section => <section key={section.title} aria-label={section.title}>
          <h3>{section.title}</h3>
          <div>
            {section.skills.map(skill => <button key={skill.id} type="button" className="skill-picker-skill"
              aria-pressed={adding ? chosen.includes(skill.id) : undefined} onClick={() => pick(skill.id)}>
              <img src={icons[skill.id]} alt="" width={40} height={40} />
              <span>{nameOf(skill, language)}</span>
            </button>)}
          </div>
        </section>)}
      </div>
    </div>
  </Modal>;
}
