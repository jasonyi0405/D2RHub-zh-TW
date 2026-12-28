use crate::capabilities::runeword_tracker::{self, Snapshot};
use crate::state::SharedState;
use std::collections::BTreeMap;
use tauri_plugin_dialog::DialogExt;

const MAX_EXPORT_BYTES: usize = 256 * 1024;

#[tauri::command(async)]
pub(crate) fn runeword_get_progress(
    state: tauri::State<'_, SharedState>,
) -> Result<Snapshot, String> {
    runeword_tracker::snapshot(state.inner())
}

#[tauri::command(async)]
pub(crate) fn runeword_set_completed(
    app: tauri::AppHandle,
    state: tauri::State<'_, SharedState>,
    account_id: String,
    ids: Vec<String>,
    completed: bool,
) -> Result<Snapshot, String> {
    runeword_tracker::set_completed(&app, state.inner(), &account_id, ids, completed)
}

#[tauri::command(async)]
pub(crate) fn runeword_replace_completed(
    app: tauri::AppHandle,
    state: tauri::State<'_, SharedState>,
    account_id: String,
    ids: Vec<String>,
) -> Result<Snapshot, String> {
    runeword_tracker::replace_completed(&app, state.inner(), &account_id, ids)
}

#[tauri::command(async)]
pub(crate) fn runeword_set_wanted(
    app: tauri::AppHandle,
    state: tauri::State<'_, SharedState>,
    account_id: String,
    ids: Vec<String>,
    wanted: bool,
) -> Result<Snapshot, String> {
    runeword_tracker::set_wanted(&app, state.inner(), &account_id, ids, wanted)
}

#[tauri::command(async)]
pub(crate) fn runeword_add_runes(
    app: tauri::AppHandle,
    state: tauri::State<'_, SharedState>,
    account_id: String,
    changes: BTreeMap<u8, i32>,
) -> Result<Snapshot, String> {
    runeword_tracker::add_runes(&app, state.inner(), &account_id, changes)
}

#[tauri::command(async)]
pub(crate) fn runeword_set_always_on_top(
    app: tauri::AppHandle,
    state: tauri::State<'_, SharedState>,
    enabled: bool,
) -> Result<Snapshot, String> {
    runeword_tracker::set_always_on_top(&app, state.inner(), enabled)
}

#[tauri::command(async)]
pub(crate) fn runeword_open_window(
    app: tauri::AppHandle,
    state: tauri::State<'_, SharedState>,
) -> Result<(), String> {
    runeword_tracker::open_window(&app, state.inner())
}

/// The destination always comes from the native dialog, never from the WebView.
#[tauri::command(async)]
pub(crate) fn runeword_export_progress(
    window: tauri::WebviewWindow,
    state: tauri::State<'_, SharedState>,
    file_name: String,
    contents: String,
) -> Result<Option<String>, String> {
    runeword_tracker::snapshot(state.inner())?;
    if contents.len() > MAX_EXPORT_BYTES {
        return Err("导出内容过大".into());
    }
    let Some(selected) = window
        .dialog()
        .file()
        .set_parent(&window)
        .add_filter("TXT", &["txt"])
        .set_file_name(export_file_name(&file_name))
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let path = selected
        .into_path()
        .map_err(|error| format!("导出位置无效：{error}"))?;
    std::fs::write(&path, contents).map_err(|error| format!("导出进度失败：{error}"))?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

/// A suggestion only; anything that could redirect the dialog is dropped.
fn export_file_name(suggested: &str) -> String {
    let name: String = suggested
        .chars()
        .filter(|character| character.is_alphanumeric() || matches!(character, '-' | '_' | ' '))
        .take(80)
        .collect();
    let name = name.trim();
    format!(
        "{}.txt",
        if name.is_empty() {
            "d2r-runewords"
        } else {
            name
        }
    )
}

#[cfg(test)]
mod tests {
    use super::export_file_name;

    #[test]
    fn suggested_names_cannot_carry_a_path_or_another_extension() {
        assert_eq!(
            export_file_name("d2r_符文之語_2026-12-24"),
            "d2r_符文之語_2026-12-24.txt"
        );
        assert_eq!(
            export_file_name("..\\..\\Startup\\run.bat"),
            "Startuprunbat.txt"
        );
        assert_eq!(export_file_name(" /:* "), "d2r-runewords.txt");
    }
}
