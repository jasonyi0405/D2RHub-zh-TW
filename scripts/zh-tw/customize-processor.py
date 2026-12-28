"""Apply the reviewed local changes to the pinned processor (local only)."""
import argparse
import re
from pathlib import Path
import subprocess

BASE = "3dab28ffad54beea0ae4df2ae1a6de3adc42c3e2"
FINGERPRINT = "esc-exit-lobby-v5;window_ms=500;pause_timeout=1;hud_cleanup=0"
# Second stage: options to keep the source pause menu and to start a game on double Esc.
OPTIONS_FINGERPRINT = "esc-next-game-v5;window_ms=500;pause_timeout=1;hud_cleanup=0"
OPTIONS_PATCH = Path(__file__).with_name("processor-pause-options.patch")


def replace_once(text, old, new):
    if text.count(old) != 1:
        raise RuntimeError(f"Processor structure changed; review anchor: {old[:100]}")
    return text.replace(old, new, 1)


def apply_options(repo):
    """Apply the option patch on top of the formatted Esc-to-lobby revision."""
    if OPTIONS_FINGERPRINT in (repo / "src/generator.rs").read_text(encoding="utf-8"):
        print("Processor pause-menu options verified.")
        return
    subprocess.run(["cargo", "fmt", "--manifest-path", str(repo / "Cargo.toml")], check=True)
    subprocess.run(["git", "-C", str(repo), "apply", "--whitespace=nowarn", str(OPTIONS_PATCH)], check=True)
    print("Applied local pause-menu options.")


def customize(repo):
    sha = subprocess.check_output(["git", "-C", str(repo), "rev-parse", "HEAD"], text=True).strip()
    if sha != BASE:
        ancestor = subprocess.run(["git", "-C", str(repo), "merge-base", "--is-ancestor", BASE, sha], check=False)
        current = (repo / "src/generator.rs").read_text(encoding="utf-8")
        if ancestor.returncode != 0 or FINGERPRINT not in current:
            raise RuntimeError(f"Processor baseline changed: expected {BASE}, found {sha}. Review before adapting.")
    hostile_path = repo / "src/generator/hostile.rs"
    hostile_raw = hostile_path.read_bytes()
    hostile = hostile_raw.decode("utf-8").replace("\r\n", "\n")
    if 'hostile-exit-lobby-v2;control=1;esc=5' not in hostile:
        hostile = replace_once(hostile, 'recipe_version: 1,\n        fingerprint: "hostile-restart-v1;control=1;esc=4"',
                               'recipe_version: 2,\n        fingerprint: "hostile-exit-lobby-v2;control=1;esc=5"')
        hostile = replace_once(hostile, '    let supported = feature_group();', '''    if group.recipe_version == 1 && group.fingerprint == "hostile-restart-v1;control=1;esc=4" {
        return Ok(());
    }
    let supported = feature_group();''')
        hostile = hostile.replace("敌对自动重开", "敌对自动退房")
        hostile_path.write_bytes(hostile.replace("\n", "\r\n" if b"\r\n" in hostile_raw else "\n").encode("utf-8"))
    target = repo / "src/generator.rs"
    raw = target.read_bytes()
    text = raw.decode("utf-8").replace("\r\n", "\n")
    if OPTIONS_FINGERPRINT in text:
        return
    if FINGERPRINT in text:
        if ('fn esc_exit_to_lobby_layout()' not in text
                or not re.search(r"\(\s*QUICK_RECREATE_ESC_ARM_PANEL\s*,\s*esc_exit_arm_layout\(\)\s*\)", text)):
            raise RuntimeError("Partial processor customization; inspect the working tree.")
        if '"name": "D2RHubEscExitDisarmBeforeExit"' not in text:
            text = replace_once(text,
                '{ "type": "TimerWidget", "name": "D2RHubEscExitCommit",',
                '{ "type": "TimerWidget", "name": "D2RHubEscExitDisarmBeforeExit",\n'
                '              "fields": { "time": 0.05, "message": "PanelManager:ClosePanel:D2RHubQuickRecreateEscArm" } },\n'
                '            { "type": "TimerWidget", "name": "D2RHubEscExitCommit",')
            target.write_bytes(text.replace("\n", "\r\n" if b"\r\n" in raw else "\n").encode("utf-8"))
        print("Processor Esc-to-lobby revision verified.")
        return
    helper = r'''
// Local zh-TW: keep room creation/recreation controllers intact. Only the
// double-Esc receiver (also used by hostile handling) exits to the lobby.
fn esc_exit_arm_layout() -> serde_json::Value {
    let mut arm = quick_recreate_esc_arm_layout();
    arm["children"][0]["fields"]["onClickMessage"] =
        serde_json::json!("PanelManager:OpenPanel:D2RHubEscExitToLobby");
    arm
}

fn esc_exit_to_lobby_layout() -> serde_json::Value {
    serde_json::json!({
        "type": "MainMenuHDPanel",
        "name": "D2RHubEscExitToLobby",
        "fields": { "rect": { "x": -9999, "y": -9999, "scale": 0.01 } },
        "children": [
            close_esc_arm_timer(),
            { "type": "TimerWidget", "name": "D2RHubEscExitOpenPause",
              "fields": { "time": 0.01, "message": "PanelManager:OpenPanel:PauseLayoutGarden" } },
            { "type": "TimerWidget", "name": "D2RHubEscExitDisarmBeforeExit",
              "fields": { "time": 0.05, "message": "PanelManager:ClosePanel:D2RHubQuickRecreateEscArm" } },
            { "type": "TimerWidget", "name": "D2RHubEscExitCommit",
              "fields": { "time": 0.05, "message": "PausePanelMessage:ExitGame" } },
            { "type": "TimerWidget", "name": "D2RHubEscExitClose",
              "fields": { "time": 0.05, "message": "PanelManager:ClosePanel:D2RHubEscExitToLobby" } }
        ]
    })
}

'''
    text = replace_once(text, "fn esc_next_game_feature_group() -> ModFeatureGroup {", helper + "fn esc_next_game_feature_group() -> ModFeatureGroup {")
    text = replace_once(text, 'recipe_version: 4,\n        fingerprint: "esc-next-game-v4;window_ms=500;pause_timeout=1;hud_cleanup=0"', f'recipe_version: 5,\n        fingerprint: "{FINGERPRINT}"')
    start = text.index("fn install_esc_next_game(")
    end = text.index("fn configure_standalone_pause_escape(", start)
    function = text[start:end]
    function = replace_once(function, "quick_recreate_esc_arm_layout(),", "esc_exit_arm_layout(),")
    function = replace_once(function, "(QUICK_RECREATE_PANEL, quick_recreate_layout()),", '(QUICK_RECREATE_PANEL, quick_recreate_layout()),\n        ("D2RHubEscExitToLobby", esc_exit_to_lobby_layout()),')
    function = function.replace("双击 Esc 下一局需要", "双击 Esc 返回大厅需要")
    text = text[:start] + function + text[end:]
    text = replace_once(text, "if esc_arm != quick_recreate_esc_arm_layout() {", "if esc_arm != quick_recreate_esc_arm_layout() && esc_arm != esc_exit_arm_layout() {")
    tests = r'''
    #[test]
    fn local_double_esc_exits_without_recreating_and_is_idempotent() {
        let root = std::env::temp_dir().join(format!("d2rhub-esc-lobby-{}", uuid::Uuid::new_v4()));
        write_room_tool_baseline(&root);
        for _ in 0..2 {
            install_esc_next_game(&root, None, true).unwrap();
            let arm = read_local_or_casc_json(&root, None,
                &format!("{UI_LAYOUTS_DIRECTORY}/{QUICK_RECREATE_ESC_ARM_PANEL}hd.json")).unwrap();
            assert_eq!(arm, esc_exit_arm_layout());
            assert!(layout_has_direct_timed_message(&arm,
                "PanelManager:ClosePanel:D2RHubQuickRecreateEscArm", 0.5));
            let exit = read_local_or_casc_json(&root, None,
                &format!("{UI_LAYOUTS_DIRECTORY}/D2RHubEscExitToLobbyhd.json")).unwrap();
            assert_eq!(exit, esc_exit_to_lobby_layout());
            assert!(layout_has_direct_timed_message(&exit, "PausePanelMessage:ExitGame", 0.05));
            let serialized = serde_json::to_string(&exit).unwrap();
            for forbidden in ["CharacterSelect:", "CreateGame:", "JoinGame:"] {
                assert!(!serialized.contains(forbidden));
            }
            // The room module's separate next-game controller is unaffected.
            let quick = read_local_or_casc_json(&root, None,
                &format!("{UI_LAYOUTS_DIRECTORY}/{QUICK_RECREATE_PANEL}hd.json")).unwrap();
            assert_eq!(quick, quick_recreate_layout());
            for path in PAUSE_LAYOUTS {
                let pause = read_local_or_casc_json(&root, None, path).unwrap();
                assert_eq!(layout_field_value_count(&pause,
                    "PanelManager:OpenPanel:D2RHubQuickRecreateEscArm"), 1);
                assert!(layout_has_direct_timed_message(&pause,
                    "PanelManager:ClosePanel:D2RHubQuickRecreateEscArm", 0.5));
            }
        }
        assert_eq!(esc_next_game_feature_group().recipe_version, 5);
        std::fs::remove_dir_all(root).unwrap();
    }

'''
    text = replace_once(text, "    fn esc_removes_legacy_hud_cleanup_and_keeps_pause_timeout() {", "    fn esc_removes_legacy_hud_cleanup_and_keeps_pause_timeout() {")
    marker = "    #[test]\n    fn esc_removes_legacy_hud_cleanup_and_keeps_pause_timeout() {"
    text = replace_once(text, marker, tests + marker)
    text = text.replace("已安装独立敌对提示音与双击 Esc 下一局", "已安装独立敌对提示音与双击 Esc 返回大厅")
    target.write_bytes(text.replace("\n", "\r\n" if b"\r\n" in raw else "\n").encode("utf-8"))
    readme = repo / "README.md"
    original = readme.read_bytes()
    note = ("# 本機繁中修訂\n\n"
            "基準加工器 1.4.0-beta.31；本版獨立雙擊 Esc 模組為 r5。局內 0.5 秒內雙擊 Esc 僅離開目前遊戲、返回大廳，不載入角色或自動建立下一局。"
            "敵對處理也只離局。單擊、逾時返回與其他房間工具保持原有流程。舊 Mod 請重新加工並重啟遊戲。以下保留上游歷史說明。\n\n")
    readme.write_bytes(note.encode("utf-8") + original)
    print(f"Applied local Esc-to-lobby r5 to {sha}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", required=True, type=Path)
    processor = parser.parse_args().repo.resolve()
    customize(processor)
    apply_options(processor)
