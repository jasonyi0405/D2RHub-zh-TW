import { invokeCommand } from "../../platform/tauri";
import { withTaiwanLocale, type UiLanguage } from "../../localization/locale";

export const TZ_BAR_CHANGED = "tz-bar-changed" as const;
export const TZ_TOKEN_PAGE = "https://www.d2tz.info/user-profile";

export type TzBarLayout = "horizontal" | "vertical";
export type TzBarSource = "auto" | "cn" | "international";
export type TzBarOrigin = "cn" | "token" | "public" | "custom";
export type TzTokenProblem = "required" | "expired" | "invalid";

/** Initials of the time left, the current and the next zone. */
export const TZ_BAR_ORDERS = ["rcn", "rnc", "crn", "cnr", "ncr", "nrc"] as const;
export type TzBarOrder = typeof TZ_BAR_ORDERS[number];
export const TZ_BAR_FONT_SIZES = [12, 14, 16, 18, 20, 22, 24, 28, 32, 36] as const;

export const TZ_BAR_DEFAULT_COLORS = {
  current_color: "#AF64FD",
  next_color: "#FF9900",
  time_color: "#90EE90",
} as const;
export type TzBarColor = keyof typeof TZ_BAR_DEFAULT_COLORS;

export interface TzBarSettings {
  enabled: boolean;
  show_current: boolean;
  layout: TzBarLayout;
  order: TzBarOrder;
  font_size: number;
  follow_window_size: boolean;
  bold: boolean;
  current_color: string;
  next_color: string;
  time_color: string;
  show_progress: boolean;
  progress_place: "top" | "bottom";
  /** Empty for the system fonts the bar was calibrated with. */
  font_family: string;
  background_opacity: number;
  /** Window title; empty for every game window. */
  target_window: string;
  position: { anchor: number; offset_x: number; offset_y: number };
  favorites: string[];
  remind_favorites: boolean;
  speak_favorites: boolean;
  voice_volume: number;
  source: TzBarSource;
}

export type TzFetchError =
  | { code: "network" | "not_ready" | "format" | "cancelled" }
  | { code: "status"; status: number };

export interface TzBarState {
  settings: TzBarSettings;
  unlocked: boolean;
  /** Whether the international source is the one in use. */
  international: boolean;
  has_token: boolean;
  origin: TzBarOrigin | null;
  updated_at: number | null;
  token_problem: TzTokenProblem | null;
  error: TzFetchError | null;
}

export interface TzBarOptions {
  fonts: { label: string; family: string }[];
  windows: string[];
  places: { codes: string[]; names: Record<UiLanguage, string> }[];
  voice_available: boolean;
}

export interface TzTokenTest {
  origin: TzBarOrigin;
  token_problem: TzTokenProblem | null;
  error: TzFetchError | null;
  current: boolean;
}

export const tzBarGateway = {
  state: () => invokeCommand<TzBarState>("tz_bar_get_state"),
  options: () => invokeCommand<TzBarOptions>("tz_bar_get_options"),
  change: (changes: Partial<TzBarSettings>) =>
    invokeCommand<TzBarState>("tz_bar_change_settings", { changes }),
  resetPosition: () => invokeCommand<TzBarState>("tz_bar_reset_position"),
  setUnlocked: (unlocked: boolean) => invokeCommand<TzBarState>("tz_bar_set_unlocked", { unlocked }),
  setPreview: (open: boolean) => invokeCommand<void>("tz_bar_set_preview", { open }),
  token: () => invokeCommand<string>("tz_bar_get_token"),
  saveToken: (token: string) => invokeCommand<TzBarState>("tz_bar_save_token", { token }),
  testToken: (token: string) => invokeCommand<TzTokenTest>("tz_bar_test_token", { token }),
  testVoice: (volume: number) => invokeCommand<void>("tz_bar_test_voice", { volume }),
  openTokenPage: async () => {
    const { open } = await import("@tauri-apps/plugin-shell");
    await open(TZ_TOKEN_PAGE);
  },
};

const COPY = withTaiwanLocale({
  "zh-CN": {
    title: "TZ 追踪条",
    enable: "显示 TZ 追踪条",
    enableHelp: "在游戏窗口上显示剩余时间、当前与下一个邪恶区域；鼠标会穿透，不影响操作。",
    rowHelp: "在游戏窗口上显示一条透明的邪恶区域信息；悬浮窗主题、背景不透明度和“全部移回”不影响它。",
    openSettings: "设置",
    content: "显示内容",
    appearance: "外观",
    placement: "位置与窗口",
    data: "数据来源",
    reminders: "提醒",
    showCurrent: "显示当前场景",
    layout: "排列方式",
    horizontal: "横向",
    vertical: "竖向",
    order: "显示顺序",
    remaining: "剩余时间",
    current: "当前",
    next: "下一个",
    showProgress: "显示进度条",
    progressPlace: "进度条位置",
    top: "上面",
    bottom: "下面",
    fontSize: "字体大小",
    followWindow: "跟着窗口缩放",
    followWindowHelp: "关闭后，在每个游戏窗口上大小都一样。",
    bold: "粗体",
    currentColor: "当前场景颜色",
    nextColor: "下一个场景颜色",
    timeColor: "剩余时间颜色",
    timeColorHelp: "进度条会跟着变。",
    restore: "还原",
    font: "字体",
    systemFont: "系统默认",
    opacity: "背景不透明度",
    target: "目标窗口",
    allWindows: "所有游戏窗口",
    notOpen: "{name}（没有打开）",
    lock: "锁定位置",
    lockHelp: "取消勾选后，可以在游戏里用左键拖动追踪条。在游戏里按住 Ctrl+Alt，在追踪条上按右键也能移动。",
    resetPosition: "恢复默认位置",
    resetDone: "已恢复默认位置",
    source: "数据来源",
    sourceAuto: "自动（按语言）",
    sourceCn: "国服",
    sourceInternational: "国际服",
    token: "API Token",
    tokenPlaceholder: "空白＝使用公用来源",
    showToken: "按住显示",
    getToken: "获取 Token",
    test: "测试",
    save: "保存",
    usingSource: "目前使用：{source}",
    updatedAt: "最后更新：{time}",
    notUpdated: "还没有取得数据",
    originCn: "国服来源",
    originToken: "d2tz.info（个人 Token）",
    originPublic: "公用来源",
    originCustom: "自定义网址",
    tokenRequired: "请填入 API Token",
    tokenExpired: "API Token 已过期，请重新获取再填一次",
    tokenInvalid: "API Token 无效，请确认有没有填错",
    errorNetwork: "连不上服务器，会自动重试",
    errorStatus: "服务器返回 HTTP {status}，会自动重试",
    errorNotReady: "服务器的数据还没更新，会自动重试",
    errorFormat: "收到的数据格式不对，会自动重试",
    testGood: "可以使用，已取得当前场景",
    testStale: "连得上，但没有当前场景的数据",
    favorites: "最爱场景",
    favoritesCount: "已选 {count} 个",
    favoritesFilter: "搜索场景",
    favoritesNone: "没有符合的场景",
    remind: "最爱场景提醒",
    remindHelp: "排进下一个、开始前 5 分钟、开始时各提醒一次：名称闪烁 10 秒并播放提示音。",
    speak: "最爱场景语音提醒",
    speakHelp: "另外用 Windows 内置的语音念出场景名称。",
    noVoice: "这台电脑没有安装这个语言能用的语音，所以不能打开。",
    volume: "语音音量",
    off: "追踪条已关闭",
  },
  "en-US": {
    title: "TZ Bar",
    enable: "Show the TZ Bar",
    enableHelp: "Shows the time left, the current and the next Terror Zone on the game window. The mouse passes through it.",
    rowHelp: "A transparent line of Terror Zone info on the game window. The overlay theme, background opacity and Move all here do not affect it.",
    openSettings: "Settings",
    content: "Content",
    appearance: "Appearance",
    placement: "Position & window",
    data: "Data source",
    reminders: "Reminders",
    showCurrent: "Show the current zone",
    layout: "Layout",
    horizontal: "Horizontal",
    vertical: "Vertical",
    order: "Order",
    remaining: "Time left",
    current: "Current",
    next: "Next",
    showProgress: "Show the progress bar",
    progressPlace: "Progress bar position",
    top: "Above",
    bottom: "Below",
    fontSize: "Font size",
    followWindow: "Scale with the window",
    followWindowHelp: "When off, the bar has the same size on every game window.",
    bold: "Bold",
    currentColor: "Current zone color",
    nextColor: "Next zone color",
    timeColor: "Time left color",
    timeColorHelp: "The progress bar uses it too.",
    restore: "Restore",
    font: "Font",
    systemFont: "System default",
    opacity: "Background opacity",
    target: "Target window",
    allWindows: "All game windows",
    notOpen: "{name} (not open)",
    lock: "Lock position",
    lockHelp: "Turn this off to drag the bar in the game with the left button. You can also hold Ctrl+Alt in the game and right-click the bar to move it.",
    resetPosition: "Reset position",
    resetDone: "Back to the default position",
    source: "Data source",
    sourceAuto: "Automatic (by language)",
    sourceCn: "China server",
    sourceInternational: "International servers",
    token: "API Token",
    tokenPlaceholder: "Empty = use the public source",
    showToken: "Hold to show",
    getToken: "Get a Token",
    test: "Test",
    save: "Save",
    usingSource: "In use: {source}",
    updatedAt: "Last update: {time}",
    notUpdated: "No data yet",
    originCn: "China source",
    originToken: "d2tz.info (your Token)",
    originPublic: "Public source",
    originCustom: "Your own address",
    tokenRequired: "Enter an API Token",
    tokenExpired: "The API Token expired. Get a new one and enter it again.",
    tokenInvalid: "The API Token is not valid. Check it for typing errors.",
    errorNetwork: "Cannot reach the server. Trying again automatically.",
    errorStatus: "The server answered HTTP {status}. Trying again automatically.",
    errorNotReady: "The server has no new data yet. Trying again automatically.",
    errorFormat: "The data has an unknown format. Trying again automatically.",
    testGood: "It works: the current zone was received",
    testStale: "Connected, but there is no data for the current zone",
    favorites: "Favorite zones",
    favoritesCount: "{count} selected",
    favoritesFilter: "Search zones",
    favoritesNone: "No matching zone",
    remind: "Favorite zone reminder",
    remindHelp: "Reminds you when it is queued as next, 5 minutes before and when it starts: the name blinks for 10 seconds with a chime.",
    speak: "Spoken favorite zone reminder",
    speakHelp: "Also reads the zone name with the voice built into Windows.",
    noVoice: "This computer has no voice installed for this language, so this cannot be turned on.",
    volume: "Voice volume",
    off: "The bar is off",
  },
});

export type TzBarCopy = Record<keyof typeof COPY["en-US"], string>;

/** The bar itself says 目前, so the page that sets it up does too. */
export const TZ_BAR_COPY: Record<UiLanguage, TzBarCopy> = {
  ...COPY,
  "zh-TW": {
    ...COPY["zh-TW"],
    enableHelp: "在遊戲視窗上顯示剩餘時間、目前與下一個場景；滑鼠會穿透，不影響操作。",
    rowHelp: "在遊戲視窗上顯示一條透明的 TZ 資訊；懸浮視窗主題、背景不透明度和「全部移回」都不影響它。",
    showCurrent: "顯示目前場景",
    current: "目前",
    currentColor: "目前場景顏色",
    vertical: "直向",
    fontSize: "字體大小",
    sourceAuto: "自動（依語言）",
    getToken: "取得 Token",
    tokenExpired: "API Token 已過期，請重新產生再填一次",
    noVoice: "這台電腦沒有安裝這個語言能用的語音，所以不能開啟。",
    testGood: "可以使用，已取得目前場景",
    testStale: "連得上，但沒有目前場景的資料",
  },
};

/** Fills `{name}` placeholders after the language was chosen. */
export function fill(text: string, values: Record<string, string | number>): string {
  return text.replace(/\{(\w+)\}/g, (token, name: string) => name in values ? String(values[name]) : token);
}

export function orderLabel(order: TzBarOrder, copy: TzBarCopy): string {
  const names = { r: copy.remaining, c: copy.current, n: copy.next };
  return [...order].map(code => names[code as keyof typeof names]).join(" → ");
}

export function tokenProblemText(problem: TzTokenProblem, copy: TzBarCopy): string {
  return { required: copy.tokenRequired, expired: copy.tokenExpired, invalid: copy.tokenInvalid }[problem];
}

export function fetchErrorText(error: TzFetchError, copy: TzBarCopy): string {
  switch (error.code) {
    case "status": return fill(copy.errorStatus, { status: error.status });
    case "not_ready": return copy.errorNotReady;
    case "format": return copy.errorFormat;
    default: return copy.errorNetwork;
  }
}

export function originText(origin: TzBarOrigin, copy: TzBarCopy): string {
  return { cn: copy.originCn, token: copy.originToken, public: copy.originPublic, custom: copy.originCustom }[origin];
}
