//! Commands of the Terror Zone bar's settings page.

use crate::capabilities::tz_bar::{
    TestResult, TzBar, TzBarHost, TzBarOptions, TzBarState as BarState,
};
use serde_json::{Map, Value};
use std::sync::Arc;
use tauri::{Emitter, Manager};

pub(crate) const CHANGED_EVENT: &str = "tz-bar-changed";

struct AppHost(tauri::AppHandle);

impl TzBarHost for AppHost {
    fn changed(&self) {
        if let Err(error) = self.0.emit_to("main", CHANGED_EVENT, ()) {
            crate::logger::log_msg("WARN", "TzBar", &format!("通知设置页失败：{error}"));
        }
    }
}

/// The bar is an extra: when its settings cannot be opened the rest of D2RHub
/// still starts, and the settings page says why.
pub(crate) struct TzBarSlot(Result<Arc<TzBar>, String>);

pub(crate) fn manage(app: &tauri::AppHandle, app_data: &std::path::Path) {
    let bar = TzBar::open(app_data, Box::new(AppHost(app.clone()))).map(Arc::new);
    if let Err(error) = &bar {
        crate::logger::log_msg("ERROR", "TzBar", &format!("TZ 追踪条不可用：{error}"));
    }
    app.manage(TzBarSlot(bar));
}

pub(crate) fn bar(app: &tauri::AppHandle) -> Result<Arc<TzBar>, String> {
    let slot = app.try_state::<TzBarSlot>();
    match slot.as_deref() {
        Some(TzBarSlot(Ok(bar))) => Ok(bar.clone()),
        _ => Err("TZ 追踪条不可用，请查看日志".to_string()),
    }
}

#[tauri::command(async)]
pub(crate) fn tz_bar_get_state(app: tauri::AppHandle) -> Result<BarState, String> {
    Ok(bar(&app)?.state())
}

#[tauri::command(async)]
pub(crate) fn tz_bar_get_options(app: tauri::AppHandle) -> Result<TzBarOptions, String> {
    Ok(bar(&app)?.options())
}

#[tauri::command(async)]
pub(crate) fn tz_bar_change_settings(
    app: tauri::AppHandle,
    changes: Map<String, Value>,
) -> Result<BarState, String> {
    bar(&app)?.change(changes)
}

#[tauri::command(async)]
pub(crate) fn tz_bar_reset_position(app: tauri::AppHandle) -> Result<BarState, String> {
    bar(&app)?.reset_position()
}

#[tauri::command(async)]
pub(crate) fn tz_bar_set_unlocked(
    app: tauri::AppHandle,
    unlocked: bool,
) -> Result<BarState, String> {
    Ok(bar(&app)?.set_unlocked(unlocked))
}

/// While the settings page is open the bar also shows behind D2RHub.
#[tauri::command(async)]
pub(crate) fn tz_bar_set_preview(app: tauri::AppHandle, open: bool) -> Result<(), String> {
    bar(&app)?.set_preview(open);
    Ok(())
}

/// Only for the masked field on the settings page.
#[tauri::command(async)]
pub(crate) fn tz_bar_get_token(app: tauri::AppHandle) -> Result<String, String> {
    Ok(bar(&app)?.token())
}

#[tauri::command(async)]
pub(crate) fn tz_bar_save_token(app: tauri::AppHandle, token: String) -> Result<BarState, String> {
    bar(&app)?.save_token(&token)
}

#[tauri::command(async)]
pub(crate) fn tz_bar_test_token(
    app: tauri::AppHandle,
    token: String,
) -> Result<TestResult, String> {
    Ok(bar(&app)?.test_token(&token))
}

#[tauri::command(async)]
pub(crate) fn tz_bar_test_voice(app: tauri::AppHandle, volume: u32) -> Result<(), String> {
    bar(&app)?.test_voice(volume)
}
