use crate::commands::account::AccountManager;
use crate::commands::utils::{sanitize_folder_name, shared_system, silent_cmd};
use crate::domain::config::GlobalConfig;
use crate::error::AppError;
use crate::launch_context::paths_have_same_identity;
use crate::state::{AccountLifecycleLease, SharedState};
use sysinfo::ProcessesToUpdate;

fn paths_match_config(config_path: &str, requested_path: &str) -> bool {
    if config_path.trim().is_empty() || requested_path.trim().is_empty() {
        return false;
    }
    paths_have_same_identity(
        std::path::Path::new(config_path),
        std::path::Path::new(requested_path),
    )
}

fn ensure_browser_path_allowed(config: &GlobalConfig, browser_path: &str) -> Result<(), AppError> {
    if !paths_match_config(&config.browser_path, browser_path) {
        return Err(AppError::FileError(
            "浏览器路径必须使用已保存的全局配置".to_string(),
        ));
    }
    Ok(())
}

fn ensure_allowed_bnet_login_url(url: &str) -> Result<(), AppError> {
    let lower = url.to_lowercase();
    let allowed_prefixes = [
        "https://kr.battle.net/login/",
        "https://us.battle.net/login/",
        "https://eu.battle.net/login/",
        "https://account.battlenet.com.cn/login/",
    ];
    let allowed_host = allowed_prefixes
        .iter()
        .any(|prefix| lower.starts_with(prefix));
    let query = lower
        .split_once('?')
        .map(|(_, query)| query.split('#').next().unwrap_or(query));
    let has_query_parameter = |expected_name: &str, expected_value: &str| {
        query.is_some_and(|query| {
            query.split('&').any(|parameter| {
                parameter
                    .split_once('=')
                    .is_some_and(|(name, value)| name == expected_name && value == expected_value)
            })
        })
    };
    let expected_query =
        has_query_parameter("externalchallenge", "login") && has_query_parameter("app", "osi");
    if allowed_host && expected_query {
        Ok(())
    } else {
        Err(AppError::FileError(
            "仅允许打开 Battle.net Token 登录页面".to_string(),
        ))
    }
}
fn browser_profile_name(account_id: &str) -> String {
    format!("D2RHub-{}", sanitize_folder_name(account_id))
}

fn browser_profile_paths(local_dir: &std::path::Path, account_id: &str) -> [std::path::PathBuf; 2] {
    let profile_name = browser_profile_name(account_id);
    [
        local_dir
            .join("Microsoft")
            .join("Edge")
            .join("User Data")
            .join(&profile_name),
        local_dir
            .join("Google")
            .join("Chrome")
            .join("User Data")
            .join(profile_name),
    ]
}

fn browser_is_edge(config: &GlobalConfig, browser_path: &str) -> bool {
    if config.browser_type.trim().is_empty() {
        browser_path.to_ascii_lowercase().contains("msedge")
    } else {
        config.browser_type.eq_ignore_ascii_case("edge")
    }
}

pub fn remove_browser_profiles_for_account(account_id: &str) -> Result<(), AppError> {
    AccountManager::validate_account_id(account_id)?;
    let Some(local_dir) = dirs::data_local_dir() else {
        return Ok(());
    };
    for profile_path in browser_profile_paths(&local_dir, account_id) {
        if profile_path.exists() {
            std::fs::remove_dir_all(profile_path)?;
        }
    }
    Ok(())
}

/// Chromium 系浏览器的无痕参数：Edge 为 InPrivate，Chrome 为 Incognito。
fn private_window_flag(config: &GlobalConfig, browser_path: &str) -> &'static str {
    if browser_is_edge(config, browser_path) {
        "--inprivate"
    } else {
        "--incognito"
    }
}

/// 以无痕窗口（Chrome Incognito／Edge InPrivate）打开浏览器。
///
/// 不传 `--user-data-dir`／`--profile-directory`，因此不会在使用者的 Chrome／Edge
/// `User Data` 下建立任何 Profile；Cookie 只存在于无痕会话，窗口关闭即丢弃。
/// `track_login` 且开启自动关闭时返回登录窗口回执，供完成或取消后关闭该窗口。
pub(crate) fn open_private_window(
    config: &GlobalConfig,
    browser_path: &str,
    url: Option<&str>,
    track_login: bool,
) -> Result<Option<String>, AppError> {
    ensure_browser_path_allowed(config, browser_path)?;
    if let Some(url) = url {
        ensure_allowed_bnet_login_url(url)?;
    }
    let mut command = silent_cmd(browser_path);
    command.args([
        private_window_flag(config, browser_path),
        "--no-first-run",
        "--no-default-browser-check",
        "--new-window",
    ]);
    if track_login && config.auto_close_browser {
        return crate::infrastructure::login_window::open(
            command,
            std::path::Path::new(browser_path),
            url,
        );
    }
    command
        .arg(url.unwrap_or("about:blank"))
        .spawn()
        .map_err(|e| AppError::FileError(format!("启动浏览器失败：{e}")))?;
    Ok(None)
}

/// 为账号打开一个无痕浏览器窗口，不建立浏览器 Profile。
#[tauri::command(async)]
pub fn launch_browser_for_account(
    app: tauri::AppHandle,
    state: tauri::State<'_, SharedState>,
    browser_path: String,
    account_id: String,
) -> Result<(), AppError> {
    let _account_lease = AccountLifecycleLease::try_acquire(state.inner(), &account_id)?;
    let original = state
        .configuration()
        .snapshot()
        .ok_or_else(|| AppError::ConfigReadError("未配置".into()))?;
    ensure_browser_path_allowed(&original, &browser_path)?;
    let config = crate::commands::global_config::detection::repair_auxiliary_path(
        state.inner(),
        &app,
        true,
    )?;
    let browser_path = config.browser_path.clone();

    AccountManager::load_meta(&config.accounts_dir, &account_id)?;
    open_private_window(&config, &browser_path, None, false)?;
    Ok(())
}

/// 检测指定类型的浏览器（chrome/edge）是否正在运行
#[tauri::command]
pub fn check_browser_running(browser_type: String) -> bool {
    let target = if browser_type == "edge" {
        "msedge"
    } else {
        "chrome"
    };
    let mut sys = shared_system().lock().unwrap_or_else(|e| e.into_inner());
    sys.refresh_processes(ProcessesToUpdate::All);
    for proc in sys.processes().values() {
        let name = proc.name().to_string_lossy().to_lowercase();
        if name.contains(target) {
            return true;
        }
    }
    false
}

/// Close only the login window for the supplied opening receipt.
#[tauri::command]
pub fn kill_browser_processes(receipt: Option<String>) {
    if let Some(receipt) = receipt {
        crate::infrastructure::login_window::close(&receipt);
    }
}

/// 以无痕窗口打开登录 URL，不建立浏览器 Profile。
#[tauri::command(async)]
pub fn open_url_in_browser(
    state: tauri::State<'_, SharedState>,
    browser_path: String,
    account_id: String,
    url: String,
) -> Result<(), AppError> {
    let _account_lease = AccountLifecycleLease::try_acquire(state.inner(), &account_id)?;
    let config = state
        .configuration()
        .snapshot()
        .ok_or_else(|| AppError::ConfigReadError("未配置".into()))?;

    ensure_browser_path_allowed(&config, &browser_path)?;
    AccountManager::load_meta(&config.accounts_dir, &account_id)?;
    open_private_window(&config, &config.browser_path, Some(&url), false)?;
    Ok(())
}

/// 以无痕窗口打开 Token 登录页，用完即丢，不建立浏览器 Profile。
///
/// 仍保留账号租约与账号存在检查，避免向导取消或账号被删除时打开登录页。
/// URL 仍受 Battle.net 登录页白名单约束。
#[tauri::command(async)]
pub fn open_token_login_url(
    state: tauri::State<'_, SharedState>,
    account_id: String,
    url: String,
) -> Result<Option<String>, AppError> {
    let _account_lease = AccountLifecycleLease::try_acquire(state.inner(), &account_id)?;
    let config = state
        .configuration()
        .snapshot()
        .ok_or_else(|| AppError::ConfigReadError("未配置".into()))?;

    if config.browser_path.trim().is_empty() {
        return Err(AppError::ConfigReadError(
            "尚未配置用于获取 Token 的浏览器".to_string(),
        ));
    }
    AccountManager::load_meta(&config.accounts_dir, &account_id)?;
    open_private_window(&config, &config.browser_path, Some(&url), true)
}

#[cfg(test)]
mod tests {
    use super::{
        browser_profile_name, browser_profile_paths, ensure_allowed_bnet_login_url,
        open_private_window, private_window_flag,
    };

    #[test]
    fn browser_windows_use_private_mode_of_configured_browser() {
        let edge = GlobalConfig {
            browser_type: "edge".to_string(),
            ..GlobalConfig::default()
        };
        let chrome = GlobalConfig {
            browser_type: "chrome".to_string(),
            ..GlobalConfig::default()
        };
        assert_eq!(
            private_window_flag(&edge, r"C:\Edge\msedge.exe"),
            "--inprivate"
        );
        assert_eq!(
            private_window_flag(&chrome, r"C:\Chrome\chrome.exe"),
            "--incognito"
        );
        let legacy = GlobalConfig::default();
        assert_eq!(
            private_window_flag(&legacy, r"C:\Edge\msedge.exe"),
            "--inprivate"
        );
        assert_eq!(
            private_window_flag(&legacy, r"C:\Chrome\chrome.exe"),
            "--incognito"
        );
    }

    #[test]
    fn private_window_still_requires_saved_browser_and_login_url() {
        let config = GlobalConfig {
            browser_type: "chrome".to_string(),
            browser_path: r"C:\Chrome\chrome.exe".to_string(),
            ..GlobalConfig::default()
        };
        assert!(open_private_window(
            &config,
            r"C:\Other\chrome.exe",
            Some("https://us.battle.net/login/en/?externalChallenge=login&app=OSI"),
            true,
        )
        .is_err());
        assert!(open_private_window(
            &config,
            &config.browser_path,
            Some("https://example.com/"),
            false
        )
        .is_err());
    }
    use crate::domain::config::GlobalConfig;
    use std::path::Path;

    #[test]
    fn browser_profiles_are_bound_to_stable_account_ids() {
        assert_eq!(browser_profile_name("acount1"), "D2RHub-acount1");
        assert_eq!(browser_profile_name("acount2"), "D2RHub-acount2");
        assert_ne!(
            browser_profile_name("acount1"),
            browser_profile_name("acount2")
        );
    }

    #[test]
    fn browser_profile_cleanup_targets_only_d2rhub_profiles() {
        let paths = browser_profile_paths(Path::new("C:/Users/Test/AppData/Local"), "acount1");
        assert!(paths.iter().all(|path| path.ends_with("D2RHub-acount1")));
        assert!(paths
            .iter()
            .any(|path| path.to_string_lossy().contains("Edge")));
        assert!(paths
            .iter()
            .any(|path| path.to_string_lossy().contains("Chrome")));
    }

    #[test]
    fn token_login_urls_require_exact_external_challenge_and_osi_app_parameters() {
        for url in [
            "https://account.battlenet.com.cn/login/zh/?externalChallenge=login&app=OSI",
            "https://kr.battle.net/login/en/?app=OSI&externalChallenge=login",
            "https://us.battle.net/login/en/?externalChallenge=login&app=OSI",
            "https://eu.battle.net/login/en/?externalChallenge=login&app=OSI",
        ] {
            ensure_allowed_bnet_login_url(url).unwrap();
        }

        for url in [
            "https://account.battlenet.com.cn/login/zh/?externalChallenge=login&app=osic",
            "https://us.battle.net/login/en/?externalChallenge=login&xapp=osi",
            "https://eu.battle.net/login/en/?externalChallenge=login2&app=osi",
        ] {
            assert!(ensure_allowed_bnet_login_url(url).is_err());
        }
    }
}
