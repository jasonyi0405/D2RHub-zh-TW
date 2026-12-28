//! Commands of the skill timers' settings page.

use crate::capabilities::room_automation_runtime::RoomAutomationCommandState;
use crate::capabilities::skill_timer::{
    icons, SkillTimer, SkillTimerHost, SkillTimerState, SoundProblem,
};
use crate::state::SharedState;
use base64::Engine;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::sync::Arc;
use tauri::{Emitter, Manager};

pub(crate) const CHANGED_EVENT: &str = "skill-timer-changed";

struct AppHost(tauri::AppHandle);

impl AppHost {
    fn state(&self) -> tauri::State<'_, SharedState> {
        self.0.state::<SharedState>()
    }
}

impl SkillTimerHost for AppHost {
    fn changed(&self) {
        if let Err(error) = self.0.emit_to("main", CHANGED_EVENT, ()) {
            crate::logger::log_msg("WARN", "SkillTimer", &format!("通知设置页失败：{error}"));
        }
    }

    fn account_of(&self, pid: u32) -> Option<String> {
        let running = self.state().multi_instance().instances().list();
        let instance = running.into_iter().find(|instance| instance.pid == pid);
        instance.map(|instance| instance.account_id)
    }

    fn process_of(&self, account: &str) -> Option<u32> {
        self.state().multi_instance().instances().pid_for(account)
    }

    fn title_of(&self, account: &str) -> Option<String> {
        let config = self.state().configuration().snapshot()?;
        let meta =
            crate::commands::account::AccountManager::load_meta(&config.accounts_dir, account)
                .ok()?;
        Some(crate::commands::launch::account_window_title(&meta))
    }

    fn main_account(&self) -> Option<String> {
        let rooms = self.0.try_state::<RoomAutomationCommandState>()?;
        let config = rooms.manager().ok()?.get_config().config;
        (!config.primary_account_id.is_empty()).then_some(config.primary_account_id)
    }
}

pub(crate) fn manage(app: &tauri::AppHandle, app_data: &std::path::Path) {
    let timer = SkillTimer::open(app_data, Box::new(AppHost(app.clone())));
    app.manage(Arc::new(timer));
}

pub(crate) fn timer(app: &tauri::AppHandle) -> Result<Arc<SkillTimer>, String> {
    app.try_state::<Arc<SkillTimer>>()
        .map(|timer| timer.inner().clone())
        .ok_or_else(|| "技能倒计时还没有准备好，请稍后再试".to_string())
}

#[tauri::command(async)]
pub(crate) fn skill_timer_get_state(app: tauri::AppHandle) -> Result<SkillTimerState, String> {
    Ok(timer(&app)?.state())
}

/// The built-in pictures by skill number, ready for an `img`.
#[tauri::command(async)]
pub(crate) fn skill_timer_get_icons() -> BTreeMap<u32, String> {
    let encode = |bytes| base64::engine::general_purpose::STANDARD.encode(bytes);
    icons()
        .map(|(id, bytes)| (id, format!("data:image/png;base64,{}", encode(bytes))))
        .collect()
}

#[tauri::command(async)]
pub(crate) fn skill_timer_change_settings(
    app: tauri::AppHandle,
    changes: Map<String, Value>,
) -> Result<SkillTimerState, String> {
    timer(&app)?.change(&changes)
}

#[tauri::command(async)]
pub(crate) fn skill_timer_choose_profile(
    app: tauri::AppHandle,
    account: String,
    profile: String,
) -> Result<SkillTimerState, String> {
    timer(&app)?.choose_profile(&account, &profile)
}

#[tauri::command(async)]
pub(crate) fn skill_timer_reset_position(
    app: tauri::AppHandle,
    profile: String,
) -> Result<SkillTimerState, String> {
    timer(&app)?.reset_position(&profile)
}

#[tauri::command(async)]
pub(crate) fn skill_timer_set_unlocked(
    app: tauri::AppHandle,
    unlocked: bool,
) -> Result<SkillTimerState, String> {
    Ok(timer(&app)?.set_unlocked(unlocked))
}

/// `None` when the settings page closes.
#[tauri::command(async)]
pub(crate) fn skill_timer_set_preview(
    app: tauri::AppHandle,
    profile: Option<String>,
) -> Result<(), String> {
    timer(&app)?.set_preview(profile);
    Ok(())
}

/// Returns why a file cannot be played.
#[tauri::command(async)]
pub(crate) fn skill_timer_try_sound(
    app: tauri::AppHandle,
    sound: u32,
    file: String,
    volume: u32,
) -> Result<Option<SoundProblem>, String> {
    Ok(timer(&app)?.try_sound(sound, file, volume).err())
}
