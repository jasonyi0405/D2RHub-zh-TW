import { useEffect, useRef } from "react";
import { X } from "lucide-react";
import { Button } from "../../components/ui/Button";
import { useShortcutRecorder } from "../../hooks/useShortcutRecorder";
import { fill } from "../tzBar/tzBar";
import { shortcutFromButton, shortcutFromKey, shortcutFromWheel } from "./keys";
import { shortcutText, type SkillTimerCopy } from "./skillTimer";

const LEFT = 0;
const RIGHT = 2;

function swallow(event: Event) {
  event.preventDefault();
  event.stopPropagation();
}

/** Letting go of a side button would go back a page. */
function swallowRelease() {
  const names = ["mouseup", "auxclick"] as const;
  const stop = () => names.forEach(name => window.removeEventListener(name, swallow, true));
  names.forEach(name => window.addEventListener(name, swallow, true));
  window.setTimeout(stop, 600);
}

/**
 * Waits for one key, mouse button or notch of the wheel, wherever the mouse
 * is. All of D2RHub's shortcuts and the timers pause meanwhile.
 */
function useKeyCapture(onKey: (shortcut: string) => void) {
  const { recordingPos, setRecordingPos } = useShortcutRecorder();
  const waiting = recordingPos !== null;
  const button = useRef<HTMLButtonElement>(null);
  const take = useRef(onKey);
  take.current = onKey;

  useEffect(() => {
    if (!waiting) return;
    const stop = () => setRecordingPos(null);
    const accept = (shortcut: string | null) => {
      if (!shortcut) return;
      stop();
      take.current(shortcut);
    };
    const onKeyDown = (event: KeyboardEvent) => {
      swallow(event);
      if (!event.repeat && !event.metaKey) accept(shortcutFromKey(event));
    };
    const onMouseDown = (event: MouseEvent) => {
      if (event.button === LEFT || event.button === RIGHT) {
        // The button itself ends the waiting with its click.
        if (!button.current?.contains(event.target as Node)) stop();
        return;
      }
      swallow(event);
      swallowRelease();
      accept(shortcutFromButton(event));
    };
    const onWheel = (event: WheelEvent) => {
      swallow(event);
      accept(shortcutFromWheel(event));
    };
    window.addEventListener("keydown", onKeyDown, true);
    window.addEventListener("mousedown", onMouseDown, true);
    window.addEventListener("wheel", onWheel, { capture: true, passive: false });
    return () => {
      window.removeEventListener("keydown", onKeyDown, true);
      window.removeEventListener("mousedown", onMouseDown, true);
      window.removeEventListener("wheel", onWheel, true);
    };
  }, [setRecordingPos, waiting]);

  return { button, waiting, toggle: () => setRecordingPos(waiting ? null : "key") };
}

interface KeyFieldProps {
  label: string;
  value: string;
  copy: SkillTimerCopy;
  /** What this key does already; only a hint. */
  conflict?: string | null;
  /** Also offers the way back to this key. */
  initial?: string;
  onChange: (shortcut: string) => void;
}

export function KeyField({ label, value, copy, conflict, initial, onChange }: KeyFieldProps) {
  const { button, waiting, toggle } = useKeyCapture(onChange);
  const text = value ? shortcutText(value, copy) : copy.noKey;
  return <div className="skill-timer-key">
    <div>
      <button ref={button} type="button" className="settings-input" data-waiting={waiting || undefined}
        data-empty={!value || undefined} aria-label={`${label}: ${waiting ? copy.pressKey : text}`} onClick={toggle}>
        {waiting ? copy.pressKey : text}
      </button>
      <Button size="sm" variant="ghost" disabled={!value} aria-label={fill(copy.clearKey, { name: label })}
        onClick={() => onChange("")}>{copy.clear}</Button>
      {initial !== undefined && <Button size="sm" variant="ghost" disabled={value === initial}
        aria-label={fill(copy.restoreKey, { name: label })} onClick={() => onChange(initial)}>{copy.restore}</Button>}
    </div>
    {conflict && <p className="skill-timer-warning" role="status">{conflict}</p>}
  </div>;
}

/** A list of keys; each can be taken out again. */
export function KeyList({ label, values, copy, onChange }: {
  label: string; values: string[]; copy: SkillTimerCopy; onChange: (values: string[]) => void;
}) {
  const { button, waiting, toggle } = useKeyCapture(shortcut => {
    if (!values.includes(shortcut)) onChange([...values, shortcut]);
  });
  return <div className="skill-timer-key-list" role="group" aria-label={label}>
    {values.map(value => {
      const text = shortcutText(value, copy);
      return <button key={value} type="button" className="skill-timer-key-chip"
        aria-label={fill(copy.clearKey, { name: text })} onClick={() => onChange(values.filter(other => other !== value))}>
        {text}<X size={12} aria-hidden="true" />
      </button>;
    })}
    <button ref={button} type="button" className="ui-button ui-button--secondary skill-timer-add-key"
      data-waiting={waiting || undefined} onClick={toggle}>{waiting ? copy.pressKey : copy.addKey}</button>
  </div>;
}
