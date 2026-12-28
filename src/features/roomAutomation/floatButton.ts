import { invokeCommand } from "../../platform/tauri";
import { withTaiwanLocale } from "../../localization/locale";

export type FloatButtonSize = "small" | "medium" | "large";

/** Preferences of the on-screen room button, stored apart from the room config. */
export interface FloatButtonSettings {
  enabled: boolean;
  size: FloatButtonSize;
}

export const floatButtonGateway = {
  read: () => invokeCommand<FloatButtonSettings>("room_automation_get_float_button"),
  save: ({ enabled, size }: FloatButtonSettings) =>
    invokeCommand<FloatButtonSettings>("room_automation_save_float_button", { enabled, size }),
  resetPosition: () => invokeCommand<FloatButtonSettings>("room_automation_reset_float_button"),
};

export const FLOAT_BUTTON_COPY = withTaiwanLocale({
  "zh-CN": {
    title: "开新房浮动按钮",
    description: "在主号的游戏窗口上显示一个按钮，连按两下等于按一次创建房间快捷键。",
    enable: "显示开新房浮动按钮",
    moduleOff: "请先启用自动跟房模块，才能使用浮动按钮。",
    size: "按钮大小",
    small: "小",
    medium: "中",
    large: "大",
    reset: "恢复默认位置",
    resetHelp: "想换位置时，在游戏里的按钮上按右键，用左键拖到想要的地方，再按一次右键钉选。",
    resetDone: "已恢复到左上角的默认位置",
  },
  "en-US": {
    title: "New-room button",
    description: "Shows a button on the creator's game window. Clicking it twice equals one press of the create-room shortcut.",
    enable: "Show the new-room button",
    moduleOff: "Enable Room Automation first to use this button.",
    size: "Button size",
    small: "Small",
    medium: "Medium",
    large: "Large",
    reset: "Reset position",
    resetHelp: "To move it, right-click the button in game, drag it with the left button, then right-click again to pin it.",
    resetDone: "Back to the default place in the top-left corner",
  },
});
