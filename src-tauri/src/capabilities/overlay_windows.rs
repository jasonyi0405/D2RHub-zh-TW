use crate::application::capability::{CapabilityDriver, CapabilityFailure, CapabilityHealth};
use crate::{domain::config::GlobalConfig, state::SharedState, window_placement};
use std::sync::Arc;
use tauri::Manager;

const STATS_OVERLAY_LABEL: &str = "stats-overlay";
const PRESERVE_PLACEMENT_MODE: &str = "preserve";

pub(crate) struct OverlayWindowCapability {
    app: tauri::AppHandle,
    label: &'static str,
}

impl OverlayWindowCapability {
    pub(crate) fn install(app: &tauri::AppHandle, label: &'static str) -> Arc<Self> {
        Arc::new(Self {
            app: app.clone(),
            label,
        })
    }
}

impl CapabilityDriver for OverlayWindowCapability {
    fn start(&self) -> Result<(), CapabilityFailure> {
        crate::logger::log_msg(
            "INFO",
            "AuxiliaryWindow",
            &format!("开始启动可选窗口 {}", self.label),
        );
        crate::auxiliary_windows::ensure_window(&self.app, self.label)
            .map_err(|error| CapabilityFailure::new("window-create-failed", error.to_string()))?;
        window_placement::set_auxiliary_window_visible_for_app(
            &self.app,
            self.label,
            true,
            Some(PRESERVE_PLACEMENT_MODE),
        )
        .map(|_| {
            crate::logger::log_msg(
                "INFO",
                "AuxiliaryWindow",
                &format!("可选窗口 {} 已显示", self.label),
            );
        })
        .map_err(|error| CapabilityFailure::new("window-show-failed", error.to_string()))
    }

    fn stop(&self) -> Result<(), CapabilityFailure> {
        crate::auxiliary_windows::destroy_window(&self.app, self.label)
            .map(|destroyed| {
                crate::logger::log_msg(
                    "INFO",
                    "AuxiliaryWindow",
                    &format!(
                        "可选窗口 {} 已{}",
                        self.label,
                        if destroyed {
                            "销毁"
                        } else {
                            "处于关闭状态"
                        }
                    ),
                );
            })
            .map_err(|error| CapabilityFailure::new("window-destroy-failed", error.to_string()))
    }

    fn health(&self) -> CapabilityHealth {
        let Some(window) = self.app.get_webview_window(self.label) else {
            return CapabilityHealth::Failed(CapabilityFailure::new(
                "window-unavailable",
                "overlay window is unavailable",
            ));
        };
        match window.is_visible() {
            Ok(true) => CapabilityHealth::Healthy,
            Ok(false) => CapabilityHealth::Degraded(CapabilityFailure::new(
                "window-hidden",
                "overlay window is hidden",
            )),
            Err(error) => CapabilityHealth::Failed(CapabilityFailure::new(
                "window-status-unavailable",
                error.to_string(),
            )),
        }
    }
}

fn show_overlay_without_blocking(app: tauri::AppHandle, label: &'static str) {
    let thread_name = format!("show-{label}");
    if let Err(error) = std::thread::Builder::new()
        .name(thread_name)
        .spawn(move || {
            if let Err(error) = window_placement::set_auxiliary_window_visible_for_app(
                &app,
                label,
                true,
                Some(PRESERVE_PLACEMENT_MODE),
            ) {
                crate::logger::log_msg(
                    "WARN",
                    "AuxiliaryWindow",
                    &format!("后台显示可选窗口 {label} 失败: {error}"),
                );
                crate::capabilities::schedule_reconcile(&app);
            }
        })
    {
        crate::logger::log_msg(
            "WARN",
            "AuxiliaryWindow",
            &format!("无法启动可选窗口 {label} 显示任务: {error}"),
        );
    }
}

fn stats_overlay_wanted(config: Option<&GlobalConfig>) -> bool {
    config.is_some_and(|config| {
        config.optional_module_runtime_allowed(crate::domain::config::OPTIONAL_MODULE_OVERLAYS)
            && config
                .optional_module_runtime_allowed(crate::domain::config::OPTIONAL_MODULE_AUTOMATION)
            && config.enable_stats_overlay
    })
}

pub(crate) fn restore_after_main_hidden(app: &tauri::AppHandle) {
    let config = app
        .try_state::<SharedState>()
        .filter(|state| state.optional_runtime_ready())
        .and_then(|state| state.configuration().snapshot());
    if stats_overlay_wanted(config.as_ref()) {
        show_overlay_without_blocking(app.clone(), STATS_OVERLAY_LABEL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_config_keeps_the_overlay_hidden() {
        assert!(!stats_overlay_wanted(None));
    }

    #[test]
    fn only_the_statistics_switch_decides() {
        for (terror_zone, stats) in [(false, true), (true, false), (true, true), (false, false)] {
            let config = GlobalConfig {
                feature_profile_prompt_revision:
                    crate::domain::config::CURRENT_FEATURE_PROFILE_PROMPT_REVISION,
                enable_tz_overlay: terror_zone,
                enable_stats_overlay: stats,
                installed_optional_modules: vec![
                    crate::domain::config::OPTIONAL_MODULE_OVERLAYS.to_string(),
                    crate::domain::config::OPTIONAL_MODULE_AUTOMATION.to_string(),
                ],
                ..GlobalConfig::default()
            };
            assert_eq!(stats_overlay_wanted(Some(&config)), stats);
        }
    }
}
