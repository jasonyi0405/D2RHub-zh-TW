import { useChineseUiCopy } from "../../../localization/useUiCopy";
import { useEffect, useLayoutEffect, useRef, useState, type Dispatch, type SetStateAction } from "react";
import { DndContext } from "@dnd-kit/core";
import { rectSortingStrategy, SortableContext } from "@dnd-kit/sortable";
import { Button } from "../../../components/ui/Button";
import { Modal } from "../../../components/ui/Modal";
import { taiwanCopy, toTaiwan, uiCopy } from "../../../localization/locale";
import { formatKnownAccountConfigError } from "../../../localization/accountConfigMessages";
import { Input } from "../../../components/ui/Input";
import { AccountLanguageFields } from "../../../components/accounts/AccountLanguageFields";
import { ResolutionInput } from "../../../components/ui/ResolutionInput";
import { CaptureWindowPositionButton } from "../../windowLayouts/CaptureWindowPositionButton";
import {
  AudioSection,
  AutomapSection,
  DisplaySection,
  GameplaySection,
  GraphicsSection,
  type SettingsMap,
} from "../gameSettings/fields";
import type { AccountMeta } from "../../../store/types";
import { useGlobalConfig } from "../../../store/globalConfig";
import { useAccountSorting } from "../../../hooks/useAccountSorting";
import { useSelectionMotion } from "../../../hooks/useSelectionMotion";
import { FRAMERATE_CAP_KEY, readFramerateCap } from "../../../utils/gameSettings";
import { accountSortAccessibility, SortableAccountOption } from "./SortableAccountOption";
import "./corePanels.css";

export type GameSettingsTab =
  | "launch"
  | "game_display"
  | "game_graphics"
  | "game_audio"
  | "game_gameplay"
  | "game_automap";

interface AccountsPanelProps {
  /** In card order, the same as the dashboard. */
  accounts: AccountMeta[];
  onReorder: (accountIds: string[]) => void | Promise<void>;
  selectedAccountId: string;
  selectedAccount?: AccountMeta;
  setSelectedAccountId: (accountId: string) => void;
  accountHasChanges: boolean;
  saveAccount: (quiet?: boolean) => Promise<boolean>;
  toggleCustomizedSettings: (accountId: string, customized: boolean) => Promise<void>;
  accountRegionLabel: (region?: string | null) => string;
  gameSettingsTab: GameSettingsTab;
  setGameSettingsTab: Dispatch<SetStateAction<GameSettingsTab>>;
  snapshotSystemSettings: () => Promise<void>;
  snapshotBusy?: boolean;
  accountNicknameDraft: string;
  setAccountNicknameDraft: Dispatch<SetStateAction<string>>;
  onOpenModManager: () => void;
  accountWinXDraft: number | null;
  setAccountWinXDraft: Dispatch<SetStateAction<number | null>>;
  accountWinYDraft: number | null;
  setAccountWinYDraft: Dispatch<SetStateAction<number | null>>;
  accountLanguageDraft: string;
  setAccountLanguageDraft: Dispatch<SetStateAction<string>>;
  accountVoiceDraft: string;
  setAccountVoiceDraft: Dispatch<SetStateAction<string>>;
  gameSettings: SettingsMap;
  gameSettingsLoading: boolean;
  gameSettingsSaving?: boolean;
  gameSettingsLoadError: string | null;
  updateGameSetting: (key: string, value: unknown) => void;
  loadGameSettings: (accountId: string) => Promise<void>;
}

const GAME_SETTINGS_TABS: ReadonlyArray<{ id: GameSettingsTab; label: string; enLabel: string }> = [
  { id: "launch", label: "启动", enLabel: "Launch" },
  { id: "game_display", label: "显示", enLabel: "Display" },
  { id: "game_graphics", label: "图形", enLabel: "Graphics" },
  { id: "game_audio", label: "音频", enLabel: "Audio" },
  { id: "game_gameplay", label: "玩法", enLabel: "Gameplay" },
  { id: "game_automap", label: "地图", enLabel: "Map" },
];

function describeGameSettingsLoadError(error: string, language?: string | null): { title: string; detail: string; rawDiagnostic?: string } {
  const localizedError = formatKnownAccountConfigError(error, language);
  if (localizedError !== null && localizedError !== error) {
    return {
      title: uiCopy("未能读取画质配置", "Could not read game settings", language),
      detail: localizedError,
      rawDiagnostic: error,
    };
  }
  if (error.includes("正在执行另一项操作")) {
    return {
      title: uiCopy("账号配置正在使用中", "Account settings are in use", language),
      detail: uiCopy("{error}。当前操作完成后重新读取。", "{error}. Reload after the current operation finishes.", language, { error }),
    };
  }
  if (error.includes("正在修改共享 Battle.net 环境")) {
    return {
      title: uiCopy("启动流程正在准备配置", "Launch is preparing account settings", language),
      detail: uiCopy("{error}。账号启动完成后重新读取。", "{error}. Reload after the account has launched.", language, { error }),
    };
  }
  if (error.includes("Settings.json") && (error.includes("不存在") || error.includes("未检测到"))) {
    return {
      title: uiCopy("尚未找到画质配置", "Game settings not found", language),
      detail: uiCopy("{error}。请先使用对应客户端进入游戏一次，再返回创建账号快照。", "{error}. Enter the game once with this client, then return to capture an account snapshot.", language, { error }),
    };
  }
  if (error.includes("序列化/反序列化") || error.includes("无效") || error.includes("为空")) {
    return {
      title: uiCopy("画质配置格式无效", "Invalid game settings format", language),
      detail: uiCopy("{error}。请让游戏重新生成 Settings.json，或恢复一份有效配置。", "{error}. Let the game recreate Settings.json, or restore a valid copy.", language, { error }),
    };
  }
  return {
    title: uiCopy("未能读取画质配置", "Could not read game settings", language),
    detail: uiCopy("{error}。请稍后重新读取；若持续失败，可在维护工具中打开运行日志。", "{error}. Reload to retry. If this continues, open the logs in Maintenance.", language, { error }),
  };
}

export function AccountsPanel({
  accounts,
  onReorder,
  selectedAccountId,
  selectedAccount,
  setSelectedAccountId,
  accountHasChanges,
  saveAccount: handleSaveAccount,
  toggleCustomizedSettings: handleToggleAccountSettingsMode,
  accountRegionLabel,
  gameSettingsTab,
  setGameSettingsTab,
  snapshotSystemSettings: handleSnapshotSystemSettings,
  snapshotBusy = false,
  accountNicknameDraft,
  setAccountNicknameDraft,
  onOpenModManager,
  accountWinXDraft,
  setAccountWinXDraft,
  accountWinYDraft,
  setAccountWinYDraft,
  accountLanguageDraft,
  setAccountLanguageDraft,
  accountVoiceDraft,
  setAccountVoiceDraft,
  gameSettings,
  gameSettingsLoading,
  gameSettingsSaving = false,
  gameSettingsLoadError,
  updateGameSetting,
  loadGameSettings,
}: AccountsPanelProps) {
  const tw = useChineseUiCopy();
  const en = useGlobalConfig(state => state.config?.app_language === "en-US");
  const sourceCopy = en ? {
    empty: "Choose Add account on the dashboard to create an account first.", select: "Select account", override: "Use account settings",
    overrideHint: "Use saved settings at launch. On first use, copy the system settings. Disabling keeps the saved copy.", token: "Web Token", bnet: "Battle.net", uninitialized: "Not initialized",
    title: "Graphics & launch", categories: "Account settings categories",
    snapshot: "Capture system settings", nickname: "Nickname", currentMod: "Current Mod", vanilla: "Original game", mods: "Manage Mods",
    windowX: "Window X", windowY: "Window Y", default: "Default", resolution: "Resolution", unlimited: "Unlimited",
    positionHint: "Saved as a new account position preset", loading: "Loading game settings. Resolution and FPS will be available shortly…", reload: "Reload settings",
    language: "Text language", voice: "Voice language", languageHint: "Used by Token launch. Takes effect the next time the game starts.",
  } : {
    empty: "请先在主界面点击“添加账号”创建新账号", select: "选择账号", override: "使用独立游戏配置",
    overrideHint: "启动时使用此账号保存的配置。首次开启时从系统复制，关闭后保留原配置。", token: "网页 Token", bnet: "战网认证", uninitialized: "未初始化",
    title: "画质与启动", categories: "账号设置分类",
    snapshot: "导入系统配置", nickname: "昵称", currentMod: "当前 Mod", vanilla: "原版游戏", mods: "Mod 管理",
    windowX: "窗口 X", windowY: "窗口 Y", default: "默认", resolution: "分辨率", unlimited: "无限制",
    positionHint: "保存为新的账号位置配置", loading: "正在读取游戏配置，分辨率和帧数稍后可调整…", reload: "重新读取",
    language: "界面语言", voice: "配音语言", languageHint: "用于 Token 直启，下次启动游戏时生效。",
  };
  const language = useGlobalConfig(state => state.config?.app_language);
  const copy = language === "zh-TW" ? taiwanCopy(sourceCopy) : sourceCopy;
  const accountStrip = useRef<HTMLDivElement>(null);
  const gameTabs = useSelectionMotion<HTMLDivElement>(gameSettingsTab);
  const [importTarget, setImportTarget] = useState<string | null>(null);
  useLayoutEffect(() => {
    const strip = accountStrip.current;
    const selected = strip?.querySelector<HTMLElement>('[data-selected="true"]');
    if (!strip || !selected || strip.scrollWidth <= strip.clientWidth) return;
    // Only move the horizontal strip. Keep the user's vertical settings position.
    const card = selected.getBoundingClientRect();
    const viewport = strip.getBoundingClientRect();
    if (card.left < viewport.left || card.right > viewport.right) {
      strip.scrollLeft += card.left - viewport.left - (viewport.width - card.width) / 2;
    }
  }, [selectedAccountId, accounts.length]);

  // Reordering locks every account, so wait for the operations that hold one.
  const sortingDisabled = snapshotBusy || gameSettingsLoading || gameSettingsSaving;
  const { orderedAccounts, sorting, dragContext } = useAccountSorting(accounts, onReorder);
  useEffect(() => {
    if (!sorting) return;
    // Esc cancels the drag (handled on the document), not the dialog around it (on the window).
    const keepDialogOpen = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      document.addEventListener("keydown", current => { if (current === event) current.stopPropagation(); }, { once: true });
    };
    window.addEventListener("keydown", keepDialogOpen, true);
    return () => window.removeEventListener("keydown", keepDialogOpen, true);
  }, [sorting]);
  const gameSubTabs = GAME_SETTINGS_TABS;
  const gameSettingsError = gameSettingsLoadError
    ? describeGameSettingsLoadError(gameSettingsLoadError, language)
    : null;
  return (
<fieldset className="accounts-settings-panel min-w-0 space-y-3 p-1" disabled={snapshotBusy} aria-busy={snapshotBusy}>
  {accounts.length === 0 ? (
    <div className="spatial-panel py-10 text-center text-sm text-text-muted" data-i18n-skip>{copy.empty}</div>
  ) : (
    <div className="grid grid-cols-[230px_minmax(0,1fr)] max-[880px]:grid-cols-1 gap-4">
      <div ref={accountStrip} className="account-settings-strip space-y-2 max-[880px]:flex max-[880px]:gap-2 max-[880px]:space-y-0 max-[880px]:overflow-x-auto">
        <DndContext {...dragContext(orderedAccounts, sortingDisabled)} accessibility={accountSortAccessibility(orderedAccounts, language)}>
        <SortableContext items={orderedAccounts.map(account => account.id)} strategy={rectSortingStrategy}>
        {orderedAccounts.map(a => {
          const active = a.id === selectedAccountId;
          const overrideEnabled = !!a.has_customized_settings;
          return (
            <SortableAccountOption key={a.id} id={a.id} name={a.display_name || a.id}
              language={language} selected={active} disabled={sortingDisabled}>
              <button
                type="button"
                aria-label={`${copy.select} ${a.display_name || a.id}`}
                aria-pressed={active}
                onClick={async () => {
                  if (a.id === selectedAccountId) return;
                  if (accountHasChanges) {
                    if (!(await handleSaveAccount(true))) return;
                  }
                  setSelectedAccountId(a.id);
                }}
                className="absolute inset-0 z-0 rounded-[inherit] focus-visible:outline focus-visible:outline-2 focus-visible:outline-accent focus-visible:outline-offset-2"
              />
              <div className="settings-account-name account-option-name pointer-events-none relative z-[1]"><span className="truncate" title={a.display_name || a.id}>{a.display_name || a.id}</span></div>
              <div className="account-option-meta pointer-events-none relative z-[1]">
                <span className="hig-badge hig-badge-neutral">{en ? ({ CN: "China", KR: "Asia", NA: "Americas", EU: "Europe", Global: "Global" } as Record<string, string>)[a.region || "CN"] || a.region : accountRegionLabel(a.region)}</span>
                <span className={a.auth_mode === "token" ? "hig-badge hig-badge-violet" : "hig-badge hig-badge-blue"}>
                  {a.auth_mode === "steam" ? "Steam" : a.auth_mode === "token" ? copy.token : copy.bnet}
                </span>
                {!a.initialized && <span className="hig-badge hig-badge-red">{copy.uninitialized}</span>}
              </div>
              <label className="account-option-custom option-line pointer-events-auto relative z-[1]" title={copy.overrideHint}>
                <input type="checkbox" className="sr-only" checked={overrideEnabled}
                  aria-label={`${a.display_name || a.id}：${copy.override}`}
                  onChange={e => void handleToggleAccountSettingsMode(a.id, e.target.checked)} />
                <span className={overrideEnabled ? "check-box checked" : "check-box"} />
                <span>{copy.override}</span>
              </label>
            </SortableAccountOption>
          );
        })}
        </SortableContext>
        </DndContext>
      </div>

      {selectedAccountId && selectedAccount && (
        <div className="setting-card min-h-[340px]">
          <div className="mb-3" data-i18n-skip>
            <div className="min-w-0">
              <p className="text-sm font-bold text-text-primary">{selectedAccount.display_name || selectedAccount.id} · {copy.title}</p>
            </div>
            <div className="mt-3 flex flex-wrap items-center justify-between gap-2">
              <div ref={gameTabs} className="section-nav" role="tablist" aria-label={copy.categories}>
                {gameSubTabs.map((tab, index) => {
                  const active = gameSettingsTab === tab.id;
                  return (
                  <button
                    key={tab.id}
                    id={`account-settings-tab-${tab.id}`}
                    type="button"
                    role="tab"
                    aria-selected={active}
                    aria-controls="account-settings-panel"
                    tabIndex={active ? 0 : -1}
                    onClick={() => setGameSettingsTab(tab.id)}
                    onKeyDown={event => {
                      if (!["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) return;
                      event.preventDefault();
                      const nextIndex = event.key === "Home"
                        ? 0
                        : event.key === "End"
                          ? gameSubTabs.length - 1
                          : event.key === "ArrowRight"
                            ? (index + 1) % gameSubTabs.length
                            : (index - 1 + gameSubTabs.length) % gameSubTabs.length;
                      const next = gameSubTabs[nextIndex];
                      setGameSettingsTab(next.id);
                      window.requestAnimationFrame(() => {
                        document.getElementById(`account-settings-tab-${next.id}`)?.focus();
                      });
                    }}

                  >
                    {en ? tab.enLabel : language === "zh-TW" ? toTaiwan(tab.label) : tab.label}
                  </button>
                  );
                })}
              </div>
              <button
                type="button"
                onClick={() => setImportTarget(selectedAccount.id)}
                disabled={gameSettingsLoading}
                className="control-btn h-8 shrink-0 px-3"
              >
                {copy.snapshot}
              </button>
            </div>
          </div>

          <div
            key={gameSettingsTab}
            id="account-settings-panel"
            role="tabpanel"
            aria-labelledby={`account-settings-tab-${gameSettingsTab}`}
          >
          {gameSettingsTab === "launch" && (
            <div className="space-y-3" data-i18n-skip>
              <div className="grid grid-cols-2 gap-3 max-[720px]:grid-cols-1">
                <Input
                  label={copy.nickname}
                  value={accountNicknameDraft}
                  onChange={e => setAccountNicknameDraft(e.target.value)}
                />
                <div className="account-mod-readonly">
                  <span>{copy.currentMod}</span>
                  <div><code>{selectedAccount?.mod_args || copy.vanilla}</code><button type="button" className="control-btn" onClick={onOpenModManager}>{copy.mods}</button></div>
                </div>
              </div>

              {selectedAccount.auth_mode === "token" && <div className="account-init">
                <div>
                  <AccountLanguageFields name="account-settings" copy={copy} language={accountLanguageDraft} voice={accountVoiceDraft}
                    setLanguage={setAccountLanguageDraft} setVoice={setAccountVoiceDraft} />
                  <p className="account-init-hint">{copy.languageHint}</p>
                </div>
              </div>}

              <div className="grid grid-cols-2 gap-3 max-[720px]:grid-cols-1">
                <Input
                  label={copy.windowX}
                  type="number"
                  value={accountWinXDraft !== null ? accountWinXDraft : ""}
                  onChange={e => setAccountWinXDraft(e.target.value !== "" ? Number(e.target.value) : null)}
                  placeholder={copy.default}
                />
                <Input
                  label={copy.windowY}
                  type="number"
                  value={accountWinYDraft !== null ? accountWinYDraft : ""}
                  onChange={e => setAccountWinYDraft(e.target.value !== "" ? Number(e.target.value) : null)}
                  placeholder={copy.default}
                />
              </div>

              <fieldset disabled={gameSettingsLoading || !!gameSettingsLoadError} className="min-w-0 grid grid-cols-2 gap-3 max-[720px]:grid-cols-1">
                <div>
                  <label className="micro-meta mb-1.5 block">{copy.resolution}</label>
                  <ResolutionInput
                    label={copy.resolution}
                    value={String(gameSettings["Screen Resolution (Windowed)"] ?? "1280x720")}
                    onChange={value => updateGameSetting("Screen Resolution (Windowed)", value)}
                  />
                </div>
                <div>
                  <label className="micro-meta mb-1.5 block">FPS</label>
                  <div className="combo-input">
                    <input
                      aria-label="FPS"
                      type="number"
                      min={0}
                      max={500}
                      list="settings-center-fps-options"
                      value={readFramerateCap(gameSettings, 60)}
                      onChange={e => updateGameSetting(FRAMERATE_CAP_KEY, Math.max(0, Math.min(500, Number(e.target.value) || 0)))}
                    />
                    <datalist id="settings-center-fps-options">
                      {[0, 30, 60, 120, 144, 240].map(f => <option key={f} value={f}>{f === 0 ? copy.unlimited : `${f} FPS`}</option>)}
                    </datalist>
                  </div>
                </div>
              </fieldset>
              <div className="flex flex-wrap items-center gap-2">
                <CaptureWindowPositionButton accountId={selectedAccountId} english={en}
                  beforeCapture={() => accountHasChanges ? handleSaveAccount(true) : Promise.resolve(true)}
                  onCaptured={account => { setAccountWinXDraft(account.window_x ?? null); setAccountWinYDraft(account.window_y ?? null); }} />
                <span className="text-xs text-text-secondary">{copy.positionHint}</span>
              </div>
            </div>
          )}

          {gameSettingsTab !== "launch" && gameSettingsLoading && (
            <div className="space-y-3 py-4">
              {[1, 2, 3].map(i => (
                <div key={i} className="h-9 skeleton rounded-lg" />
              ))}
            </div>
          )}

          {gameSettingsTab === "launch" && gameSettingsLoading && <p className="text-xs text-text-muted py-2" role="status" data-i18n-skip>{copy.loading}</p>}
          {!gameSettingsLoading && gameSettingsError && (
            <div className="rounded-lg border border-warning/40 bg-warning/5 p-4" data-i18n-skip>
              <p className="text-sm font-semibold text-text-primary">{gameSettingsError.title}</p>
              <p className="mt-1 text-xs leading-relaxed text-text-secondary">
                {gameSettingsError.detail}
              </p>
              {gameSettingsError.rawDiagnostic && (
                <details className="mt-2 text-xs text-text-secondary">
                  <summary>{uiCopy("原始诊断", "Original diagnostic", language)}</summary>
                  <p>{gameSettingsError.rawDiagnostic}</p>
                </details>
              )}
              <button
                type="button"
                className="control-btn mt-3 h-8 px-3"
                onClick={() => void loadGameSettings(selectedAccountId)}
              >
                {copy.reload}
              </button>
            </div>
          )}

          {gameSettingsTab !== "launch" && !gameSettingsLoading && !gameSettingsLoadError && (
            <div className="space-y-4">
              {gameSettingsTab === "game_display" && (
                <DisplaySection settings={gameSettings} update={updateGameSetting} />
              )}
              {gameSettingsTab === "game_graphics" && (
                <GraphicsSection settings={gameSettings} update={updateGameSetting} />
              )}
              {gameSettingsTab === "game_audio" && (
                <AudioSection settings={gameSettings} update={updateGameSetting} />
              )}
              {gameSettingsTab === "game_gameplay" && (
                <GameplaySection settings={gameSettings} update={updateGameSetting} />
              )}
              {gameSettingsTab === "game_automap" && (
                <AutomapSection settings={gameSettings} update={updateGameSetting} />
              )}
            </div>
          )}
          </div>
        </div>
      )}
    </div>
  )}
  <Modal open={!!selectedAccount && importTarget === selectedAccount.id} onClose={() => setImportTarget(null)}
    title={en ? "Replace account settings?" : tw("覆盖此账号的游戏配置？")}
    dismissible={!snapshotBusy}
    footer={<>
      <Button size="sm" disabled={snapshotBusy} onClick={() => setImportTarget(null)}>{en ? "Cancel" : tw("取消")}</Button>
      <Button size="sm" variant="danger" loading={snapshotBusy} onClick={async () => {
        if (importTarget !== selectedAccountId) return;
        await handleSnapshotSystemSettings();
        setImportTarget(null);
      }}>{en ? "Import and replace" : tw("导入并覆盖")}</Button>
    </>}>
    <p data-i18n-skip className="text-xs text-text-secondary break-words">
      {en ? "The system Settings.json will replace saved and unsaved game settings for " : tw("将使用系统 Settings.json 覆盖账号 ")}
      <strong>{selectedAccount?.display_name || selectedAccountId}</strong>
      {en ? " and enable this account’s private settings. Other accounts are unchanged." : tw(" 的游戏配置（包括未保存的修改），并启用独立配置。其他账号不受影响。")}
    </p>
  </Modal>
</fieldset>
  );
}
