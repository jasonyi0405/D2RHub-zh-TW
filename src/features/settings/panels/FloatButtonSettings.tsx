import { useEffect, useId, useState } from "react";
import { MousePointerClick } from "lucide-react";
import { Button } from "../../../components/ui/Button";
import { Toggle } from "../../../components/ui/Toggle";
import {
  FLOAT_BUTTON_COPY,
  floatButtonGateway,
  type FloatButtonSettings as Settings,
  type FloatButtonSize,
} from "../../roomAutomation/floatButton";
import { normalizeSettingsLanguage } from "../settingsRegistry";

const SIZES: readonly FloatButtonSize[] = ["small", "medium", "large"];

interface FloatButtonSettingsProps {
  /** Whether the saved room-automation config is enabled. */
  moduleEnabled: boolean;
  language?: string | null;
}

/** Applies every change at once; the room config draft is not involved. */
export function FloatButtonSettings({ moduleEnabled, language }: FloatButtonSettingsProps) {
  const copy = FLOAT_BUTTON_COPY[normalizeSettingsLanguage(language)];
  const id = useId();
  const [settings, setSettings] = useState<Settings | null>(null);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<{ error: boolean; text: string } | null>(null);

  useEffect(() => {
    let active = true;
    floatButtonGateway.read().then(
      (loaded) => { if (active) setSettings(loaded ?? null); },
      (error) => { if (active) setMessage({ error: true, text: describe(error) }); },
    );
    return () => { active = false; };
  }, []);

  const apply = async (action: () => Promise<Settings>, done?: string) => {
    setBusy(true);
    setMessage(null);
    try {
      setSettings(await action());
      if (done) setMessage({ error: false, text: done });
    } catch (error) {
      setMessage({ error: true, text: describe(error) });
    } finally {
      setBusy(false);
    }
  };
  const disabled = !moduleEnabled || !settings || busy;

  return (
    <section className="spatial-panel room-automation-pane room-automation-section room-float-button" aria-labelledby={`${id}-title`}>
      <div className="room-automation-section-heading">
        <MousePointerClick size={16} aria-hidden="true" />
        <div>
          <h3 id={`${id}-title`}>{copy.title}</h3>
          <p>{copy.description}</p>
        </div>
      </div>
      <Toggle
        checked={settings?.enabled ?? false}
        label={copy.enable}
        disabled={disabled}
        descriptionId={moduleEnabled ? undefined : `${id}-module`}
        onChange={(enabled) => settings && void apply(() => floatButtonGateway.save({ ...settings, enabled }))}
      />
      {!moduleEnabled && <p id={`${id}-module`} className="room-automation-disabled-note">{copy.moduleOff}</p>}
      <fieldset className="room-automation-choice" disabled={disabled}>
        <legend>{copy.size}</legend>
        <div className="room-automation-choice-buttons">
          {SIZES.map((size) => (
            <label key={size} data-selected={settings?.size === size ? "true" : undefined}>
              <input type="radio" name={`${id}-size`} value={size} checked={settings?.size === size}
                onChange={() => settings && void apply(() => floatButtonGateway.save({ ...settings, size }))} />
              <span>{copy[size]}</span>
            </label>
          ))}
        </div>
      </fieldset>
      <div className="room-float-button-reset">
        <Button size="sm" disabled={disabled}
          onClick={() => void apply(floatButtonGateway.resetPosition, copy.resetDone)}>{copy.reset}</Button>
        <p className="room-automation-consent-copy">{copy.resetHelp}</p>
      </div>
      {message && (message.error
        ? <p className="room-automation-field-error" role="alert">{message.text}</p>
        : <p className="text-xs text-text-muted" role="status">{message.text}</p>)}
    </section>
  );
}

function describe(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}
