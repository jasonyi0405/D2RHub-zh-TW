//! Adapter for the external processor executable and its progress/report stream.
//! Trust validation of the returned report belongs to `validation`.
use super::own_navigation::{self, Package};
use super::{inventory_resource, AudioModPrepareProgress};
use crate::application::task_runtime::TaskHandle;
use crate::domain::mod_processing::{GeneratorReport, RequestedFeatureGroups};
use crate::infrastructure::managed_process;
use crate::state::SharedState;
use std::path::Path;
use tauri::Emitter;

/// Choices for the pause menu shared by the room tools and the double-Esc module.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct PauseOptions {
    pub(super) keep_source: bool,
    pub(super) esc_starts_next_game: bool,
}

impl PauseOptions {
    /// Drop choices that do not apply to the selected modules. Hostile auto-exit presses Esc on
    /// its own, so it always requires the double-Esc module to stop in the lobby.
    pub(super) fn applicable(self, features: RequestedFeatureGroups) -> Self {
        Self {
            keep_source: self.keep_source && (features.room_tools || features.esc_next_game),
            esc_starts_next_game: self.esc_starts_next_game
                && features.esc_next_game
                && !features.hostile_auto_restart,
        }
    }

    fn arguments(self, features: RequestedFeatureGroups) -> Vec<String> {
        let options = self.applicable(features);
        let mut arguments = Vec::new();
        if options.keep_source {
            arguments.push("--keep-source-pause".to_string());
        }
        if features.esc_next_game {
            arguments.push("--esc-action".to_string());
            arguments.push(
                if options.esc_starts_next_game {
                    "next-game"
                } else {
                    "lobby"
                }
                .to_string(),
            );
        }
        arguments
    }
}

pub(super) struct GeneratorInvocation<'a> {
    pub(super) processor: &'a Path,
    pub(super) account_id: &'a str,
    pub(super) game_directory: &'a Path,
    pub(super) output_directory: &'a Path,
    pub(super) mod_name: &'a str,
    pub(super) source_directory: Option<&'a Path>,
    /// The Mod being rebuilt already carried navigation from this Hub.
    pub(super) replaces_navigation: bool,
    pub(super) navigation: Package,
    pub(super) requested_features: RequestedFeatureGroups,
    pub(super) pause_options: PauseOptions,
    pub(super) progress_ceiling: u8,
    pub(super) audio_options: Option<&'a super::rebuild::AudioOptions>,
}

pub(super) fn emit_prepare_progress(
    app: &tauri::AppHandle,
    task: Option<&TaskHandle>,
    account_id: &str,
    phase: &str,
    percent: u8,
    message: impl Into<String>,
) {
    let message = message.into();
    if let Some(task) = task {
        let _ = task.update(percent.min(99), phase, &message);
    }
    let _ = app.emit(
        "audio-mod-prepare-progress",
        AudioModPrepareProgress {
            account_id: account_id.to_string(),
            phase: phase.to_string(),
            percent: percent.min(100),
            message,
        },
    );
}

/// The label of the user's own navigation in an already processed source.
fn own_version(source: Option<&Path>) -> Option<String> {
    let manifest = super::validation::processing_manifest_path(source?)?;
    let document = serde_json::from_slice(&std::fs::read(manifest).ok()?).ok()?;
    own_navigation::of_record(&document)
}

pub(super) async fn run_audio_mod_generator(
    app: &tauri::AppHandle,
    state: &SharedState,
    task: &TaskHandle,
    invocation: GeneratorInvocation<'_>,
) -> Result<GeneratorReport, String> {
    let GeneratorInvocation {
        processor,
        account_id,
        game_directory,
        output_directory,
        mod_name,
        source_directory,
        replaces_navigation,
        mut navigation,
        requested_features,
        pause_options,
        progress_ceiling,
        audio_options,
    } = invocation;
    let command_name = if source_directory.is_some() {
        "augment"
    } else {
        "minimal"
    };
    let default_options = super::rebuild::AudioOptions::default();
    let options = audio_options.unwrap_or(&default_options);
    let mut generator_features = requested_features;
    if let Some(mode) = requested_features.nav_mode {
        let needs_package =
            super::nav_resource::needed(source_directory, mode, replaces_navigation, &navigation)?;
        if !needs_package {
            // An additive build copies the installed navigation resources.
            generator_features.nav_mode = None;
            if generator_features.generator_value().is_empty() {
                generator_features.nav_mode = Some(mode);
                // Installing it again must not turn the user's own into the official one.
                if let (Package::Keep, Some(version)) = (&navigation, own_version(source_directory))
                {
                    let (staged, changed) = super::stage_again(state, version).await?;
                    if changed {
                        return Err("更换 D2RNav 来源或内容需要使用原始 Mod 重做".into());
                    }
                    navigation = Package::Own(staged);
                }
            }
        }
    }
    let mut arguments = vec![
        command_name.to_string(),
        "--game".to_string(),
        game_directory.to_string_lossy().into_owned(),
        "--output".to_string(),
        output_directory.to_string_lossy().into_owned(),
        "--name".to_string(),
        mod_name.to_string(),
        "--areas".to_string(),
        options.areas.clone(),
        "--track".to_string(),
        options.track.clone(),
        "--gain".to_string(),
        options.gain.to_string(),
        "--features".to_string(),
        generator_features.generator_value(),
    ];
    arguments.extend(pause_options.arguments(requested_features));
    if let Some(source) = source_directory {
        arguments.push("--source".to_string());
        arguments.push(source.to_string_lossy().into_owned());
    }
    let mut progress_floor = 0;
    if inventory_resource::needed(requested_features.jcy_inventory, source_directory)? {
        emit_prepare_progress(
            app,
            Some(task),
            account_id,
            "inventory_resource",
            1,
            "正在准备 JCY 背包与仓库资源…",
        );
        progress_floor = 12.min(progress_ceiling);
        let preset =
            inventory_resource::ensure(app, state, task, progress_floor, &|percent, message| {
                emit_prepare_progress(
                    app,
                    None, // The download adapter already updated the task center.
                    account_id,
                    "inventory_resource",
                    percent.max(1),
                    message,
                );
            })
            .await
            .map_err(|error| format!("准备 JCY 背包与仓库资源失败：{error}"))?;
        arguments.push("--inventory-preset".to_string());
        arguments.push(preset.to_string_lossy().into_owned());
    }
    // Keep the extraction alive until the managed child exits, including cancellation.
    let nav_stage = if let Some(mode) = generator_features.navigation() {
        progress_floor = 20.min(progress_ceiling);
        emit_prepare_progress(
            app,
            Some(task),
            account_id,
            "navigation",
            progress_floor.min(12),
            "正在准备 D2RNav 导航资源…",
        );
        let (stage, path) = match navigation {
            Package::Own(staged) => staged.into_package(mode)?,
            Package::Keep | Package::Official => {
                super::nav_resource::prepare(app, state, task, mode, progress_floor).await?
            }
        };
        arguments.push("--nav-dir".into());
        arguments.push(path.to_string_lossy().into_owned());
        Some((stage, path))
    } else {
        None
    };
    arguments.push("--events".to_string());

    let mut command = managed_process::command(processor);
    command
        .args(arguments)
        .env_remove("D2RHUB_INVENTORY_PRESET");
    let mut report: Option<GeneratorReport> = None;
    let mut reported_error = String::new();
    let output = managed_process::run(
        &mut command,
        None,
        || task.cancellation_requested(),
        |line| {
            let Ok(value) = serde_json::from_slice::<serde_json::Value>(line) else {
                return Ok(());
            };
            match value.get("type").and_then(serde_json::Value::as_str) {
                Some("progress") => {
                    let reported_percent = value
                        .get("percent")
                        .and_then(serde_json::Value::as_u64)
                        .and_then(|percent| u8::try_from(percent).ok())
                        .unwrap_or(0);
                    emit_prepare_progress(
                        app,
                        Some(task),
                        account_id,
                        value
                            .get("phase")
                            .and_then(serde_json::Value::as_str)
                            .unwrap_or("working"),
                        progress_floor
                            + ((u16::from(reported_percent.min(100))
                                * u16::from(progress_ceiling - progress_floor))
                                / 100) as u8,
                        value
                            .get("message")
                            .and_then(serde_json::Value::as_str)
                            .unwrap_or("正在准备…"),
                    );
                }
                Some("completed") => {
                    report = Some(
                        serde_json::from_value(value.get("report").cloned().unwrap_or_default())
                            .map_err(|error| format!("生成器返回了无效结果: {error}"))?,
                    );
                }
                Some("error") => {
                    if let Some(message) = value.get("message").and_then(serde_json::Value::as_str)
                    {
                        reported_error = managed_process::bounded_diagnostic(message);
                    }
                }
                _ => {}
            }
            Ok(())
        },
    )
    .await?;
    if output.exit_code != Some(0) {
        let error = if reported_error.trim().is_empty() {
            output.stderr
        } else {
            reported_error
        };
        return Err(if error.trim().is_empty() {
            format!("识别 Mod 生成失败（退出码 {:?}）", output.exit_code)
        } else {
            error.trim().to_string()
        });
    }
    let report: GeneratorReport = report.ok_or_else(|| "生成器没有返回完成结果".to_string())?;
    if let Some((_, path)) = nav_stage.as_ref() {
        super::nav_catalog::verify_report(&report.feature_groups, path)?;
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn features(rooms: bool, esc: bool, hostile: bool) -> RequestedFeatureGroups {
        RequestedFeatureGroups::with_navigation(
            Some(true),
            Some(rooms),
            Some(esc),
            None,
            None,
            Some(hostile),
            None,
            None,
            None,
        )
        .unwrap()
    }

    #[test]
    fn pause_options_only_reach_modules_that_use_them() {
        let all = PauseOptions {
            keep_source: true,
            esc_starts_next_game: true,
        };
        assert!(all.arguments(features(false, false, false)).is_empty());
        assert_eq!(
            all.arguments(features(true, false, false)),
            ["--keep-source-pause"]
        );
        assert_eq!(
            all.arguments(features(false, true, false)),
            ["--keep-source-pause", "--esc-action", "next-game"]
        );
        // Hostile auto-exit must never start another game.
        assert_eq!(
            all.arguments(features(true, true, true)),
            ["--keep-source-pause", "--esc-action", "lobby"]
        );
        assert_eq!(
            PauseOptions::default().arguments(features(true, true, false)),
            ["--esc-action", "lobby"]
        );
    }
}
