import { useChineseUiCopy } from "../../localization/useUiCopy";
import { Button } from "../ui/Button";

export function DetectedPathButton({ path, current, en, language, disabled, onSelect }: {
  path?: string | null; current?: string; en: boolean; language?: string | null; disabled?: boolean; onSelect: (path: string) => void;
}) {
  const tw = useChineseUiCopy(language);
  const normalize = (value: string) => value.trim().replace(/\\/g, "/").replace(/\/+$/, "").toLowerCase();
  if (!path || normalize(path) === normalize(current ?? "")) return null;
  return <Button size="sm" disabled={disabled} title={path} onClick={() => onSelect(path)}>
    {en ? "Use detected path" : tw("使用识别路径")}
  </Button>;
}
