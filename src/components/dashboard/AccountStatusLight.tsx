import type { BatchMode } from "../../hooks/useAccountBatch";
import { uiCopy } from "../../localization/locale";
import { formatKnownAccountConfigError } from "../../localization/accountConfigMessages";
import { translateLegacyCopy } from "../../localization/legacy";
import { translateUiText } from "../../i18n";
import { Check, Wrench } from "lucide-react";
import "../../styles/accountStatusLight.css";

export interface AccountStatusLightProps {
  name: string;
  running: boolean;
  issue?: string | null;
  needsSetup?: boolean;
  selected?: boolean;
  mode?: BatchMode;
  disabled?: boolean;
  uncertain?: boolean;
  paused?: boolean;
  onToggle?: () => void;
  onRepair?: () => void;
  activity?: string;
  english?: boolean;
  language?: string | null;
}
export function AccountStatusLight({ name, running, issue, needsSetup, selected, mode, disabled, uncertain, paused, onToggle, onRepair, activity, english = false, language }: AccountStatusLightProps) {
  const shown = language ?? (english ? "en-US" : "zh-CN");
  const copy = (zh: string, en: string, values?: Record<string, string>) => uiCopy(zh, en, shown, values);
  const action = running ? copy("关闭", "close") : copy("启动", "launch");
  const mismatch = !!mode && mode !== (running ? "close" : "launch");
  const unknown = uncertain || issue === undefined;
  const activityLabel = activity === "关闭中" ? copy("关闭中", "Closing")
    : activity === "启动中" ? copy("启动中", "Launching") : activity;
  const status = running ? copy("运行中", "Running") : copy("未运行", "Stopped");
  const pending = needsSetup && !running;
  const issueLabel = copy("配置异常", "Needs setup");
  const displayIssue = issue ? formatKnownAccountConfigError(issue, shown) ?? translateLegacyCopy(issue, shown, text => translateUiText(text, shown)) : "";
  const label = activityLabel || (selected ? copy("待{action}", "To {action}", { action })
    : pending ? copy("待初始化", "Needs setup")
    : issue ? (running ? `${status} · ${issueLabel}` : issueLabel)
      : unknown ? copy("状态待确认", "Checking status") : status);
  const select = copy("{status}，点击选择{action}", "{status}. Click to select for {action}.", { status, action });
  const title = unknown ? copy("状态待确认，请稍后重试", "Status unavailable. Try again shortly.")
    : selected ? copy("已选中待{action}，再次点击取消", "Selected to {action}. Click to deselect.", { action })
      : mismatch ? copy("请先取消当前选择", "Clear the current selection first.")
        : pending ? copy("待初始化，点击继续配置", "Needs setup. Click to continue.")
        : issue && !running ? copy("配置异常：{issue}，点击配置", "Needs setup: {issue}. Click to configure.", { issue: displayIssue })
          : issue ? copy("{select}；配置异常：{issue}", "{select} Needs setup: {issue}", { select, issue: displayIssue }) : select;
  return <div className="account-status-control" data-paused={paused || undefined} data-i18n-skip>
    <span className="account-status-dot" aria-hidden="true" data-running={running} data-error={!!issue && !pending}
      data-pending={pending || undefined} data-busy={!!activity && !paused || undefined}
      data-selection={selected ? running ? "close" : "launch" : undefined} />
    {label && <span className="account-status-label" title={label}>{label}</span>}
    <button type="button" className="account-status-button" title={title}
      aria-label={`${name}：${title}`} aria-pressed={!!selected}
      disabled={disabled || (unknown && !selected) || mismatch}
      onPointerDown={event => event.stopPropagation()}
      onMouseDown={event => event.stopPropagation()}
      onTouchStart={event => event.stopPropagation()}
      onKeyDown={event => { if (event.key === " " || event.key === "Enter") event.stopPropagation(); }}
      onClick={event => { event.stopPropagation(); if ((pending || issue) && !running && !selected) onRepair?.(); else onToggle?.(); }}>
      {(pending || issue) && !running && !selected
        ? <Wrench size={12} aria-hidden="true" />
        : <span className="account-select-check" aria-hidden="true">{selected && <Check size={11} />}</span>}
    </button>
  </div>;
}
