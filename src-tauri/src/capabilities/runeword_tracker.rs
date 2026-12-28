//! Runeword tracker: a module-owned progress sidecar and its on-demand window.
//!
//! Nothing runs in the background. The capability only guarantees that the
//! window is gone once the module is removed; the user opens it explicitly.
use crate::application::capability::{
    CapabilityDriver, CapabilityFailure, CapabilityHealth, CapabilityId,
};
use crate::commands::account::AccountManager;
use crate::infrastructure::module_config::{ModuleConfigError, ModuleConfigStore};
use crate::state::SharedState;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use tauri::{Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewWindowBuilder, WindowEvent};

pub(crate) const RUNEWORD_TRACKER_ID: CapabilityId = CapabilityId::new("runeword-tracker");
pub(crate) const PROGRESS_EVENT: &str = "runeword-progress-updated";
const WINDOW_LABEL: &str = "runeword-tracker";
const SCHEMA_VERSION: u32 = 1;
const MAX_COMPLETED: usize = 512;
const MAX_ID_LENGTH: usize = 40;
const RUNE_NUMBERS: std::ops::RangeInclusive<u8> = 1..=33;
const MAX_RUNES: i32 = 999;

/// Outer position and inner size in physical pixels, as Windows reports them.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct WindowBounds {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct AccountProgress {
    /// Last known name, shown when the account itself has been deleted.
    name: String,
    /// Runeword ids are owned by the frontend catalogue. Unknown but well-formed
    /// ids are kept so another version's progress is never discarded.
    completed: BTreeSet<String>,
    /// Runewords to make next.
    wanted: BTreeSet<String>,
    /// Runes on hand, by rune number. Runes that ran out are left out.
    runes: BTreeMap<u8, u16>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Document {
    /// Keyed by account id. Deleting an account does not delete its progress:
    /// accounts are often deleted only to be set up again.
    accounts: BTreeMap<String, AccountProgress>,
    always_on_top: bool,
    window: Option<WindowBounds>,
}

/// An account that exists in D2RHub right now, in dashboard order.
#[derive(Clone, Debug, PartialEq)]
struct KnownAccount {
    id: String,
    name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct AccountSnapshot {
    id: String,
    name: String,
    /// The account is gone but its progress is still stored.
    removed: bool,
    completed: BTreeSet<String>,
    wanted: BTreeSet<String>,
    runes: BTreeMap<u8, u16>,
}

impl AccountSnapshot {
    fn new(id: &str, name: &str, removed: bool, progress: AccountProgress) -> Self {
        Self {
            id: id.to_string(),
            name: name.to_string(),
            removed,
            completed: progress.completed,
            wanted: progress.wanted,
            runes: progress.runes,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Snapshot {
    /// Process-local ordering between command responses and events.
    revision: u64,
    accounts: Vec<AccountSnapshot>,
    always_on_top: bool,
}

struct Progress {
    store: ModuleConfigStore,
    generation: u64,
    revision: u64,
    document: Document,
}

impl Progress {
    fn open(app_data_dir: &str) -> Result<Self, ModuleConfigError> {
        let store = ModuleConfigStore::new(app_data_dir, "runeword-tracker", SCHEMA_VERSION)?;
        let mut progress = Self {
            store,
            generation: 0,
            revision: 0,
            document: Document::default(),
        };
        progress.reload()?;
        Ok(progress)
    }

    fn reload(&mut self) -> Result<(), ModuleConfigError> {
        let (generation, document) = self
            .store
            .load::<Document>()?
            .map(|saved| (saved.generation, saved.payload))
            .unwrap_or_default();
        self.generation = generation;
        self.document = document;
        self.revision += 1;
        Ok(())
    }

    /// Applies one change and commits it before it becomes visible. Changes are
    /// deltas, so a file restored behind our back is reloaded and retried once.
    fn update(&mut self, change: impl Fn(&mut Document)) -> Result<bool, ModuleConfigError> {
        let mut retried = false;
        loop {
            let mut next = self.document.clone();
            change(&mut next);
            if next == self.document {
                return Ok(false);
            }
            match self.store.save_if_generation(self.generation, next) {
                Ok(saved) => {
                    self.generation = saved.generation;
                    self.document = saved.payload;
                    self.revision += 1;
                    return Ok(true);
                }
                Err(ModuleConfigError::GenerationConflict { .. }) if !retried => {
                    retried = true;
                    self.reload()?;
                }
                Err(error) => return Err(error),
            }
        }
    }

    fn snapshot(&self, known: &[KnownAccount]) -> Snapshot {
        let stored = &self.document.accounts;
        let current = known.iter().map(|account| {
            let progress = stored.get(&account.id).cloned().unwrap_or_default();
            AccountSnapshot::new(&account.id, &account.name, false, progress)
        });
        // Plans and runes alone do not keep a deleted account on the list.
        let removed = stored
            .iter()
            .filter(|(id, progress)| {
                !progress.completed.is_empty() && !known.iter().any(|account| account.id == **id)
            })
            .map(|(id, progress)| AccountSnapshot::new(id, &progress.name, true, progress.clone()));
        Snapshot {
            revision: self.revision,
            accounts: current.chain(removed).collect(),
            always_on_top: self.document.always_on_top,
        }
    }
}

impl Document {
    /// Changes one account and drops its entry once nothing worth keeping is left.
    fn change_account(
        &mut self,
        account_id: &str,
        known: &[KnownAccount],
        change: impl FnOnce(&mut AccountProgress),
    ) {
        let mut progress = self.accounts.remove(account_id).unwrap_or_default();
        let account = known.iter().find(|account| account.id == account_id);
        if let Some(account) = account {
            progress.name.clone_from(&account.name);
        }
        change(&mut progress);
        let planned = !progress.wanted.is_empty() || !progress.runes.is_empty();
        if !progress.completed.is_empty() || (planned && account.is_some()) {
            self.accounts.insert(account_id.to_string(), progress);
        }
    }
}

fn known_accounts(state: &SharedState) -> Vec<KnownAccount> {
    let Some(config) = state.configuration().snapshot() else {
        return Vec::new();
    };
    let mut accounts: Vec<_> = AccountManager::list_ids(&config.accounts_dir)
        .into_iter()
        .map(|id| {
            // A damaged account keeps its place instead of looking deleted.
            let (order, name) = AccountManager::load_meta(&config.accounts_dir, &id)
                .map(|account| (account.order, account.display_name))
                .unwrap_or((u32::MAX, String::new()));
            let name = if name.trim().is_empty() {
                id.clone()
            } else {
                name
            };
            (order, KnownAccount { id, name })
        })
        .collect();
    accounts.sort_by_key(|(order, _)| *order);
    accounts.into_iter().map(|(_, account)| account).collect()
}

fn validate_ids(ids: &[String]) -> Result<(), String> {
    let well_formed = |id: &String| {
        !id.is_empty()
            && id.len() <= MAX_ID_LENGTH
            && id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b' ' | b'_'))
    };
    if ids.len() > MAX_COMPLETED || !ids.iter().all(well_formed) {
        return Err("符文之语进度内容无效，未作修改".into());
    }
    Ok(())
}

static PROGRESS: Mutex<Option<Progress>> = Mutex::new(None);
/// Latest bounds reported by the open window; written when it closes.
static OPEN_BOUNDS: Mutex<Option<WindowBounds>> = Mutex::new(None);

fn require_enabled(state: &SharedState) -> Result<(), String> {
    let enabled = state.optional_runtime_ready()
        && state.configuration().snapshot().is_some_and(|config| {
            config.optional_module_runtime_allowed(crate::domain::config::OPTIONAL_MODULE_RUNEWORDS)
        });
    if enabled {
        Ok(())
    } else {
        Err("符文之语追踪器尚未添加".into())
    }
}

fn with_progress<T>(
    state: &SharedState,
    action: impl FnOnce(&mut Progress) -> Result<T, ModuleConfigError>,
) -> Result<T, String> {
    let mut slot = PROGRESS.lock();
    if slot.is_none() {
        *slot = Some(Progress::open(&state.app_data_dir).map_err(|error| error.to_string())?);
    }
    let progress = slot.as_mut().ok_or("符文之语进度不可用")?;
    action(progress).map_err(|error| error.to_string())
}

pub(crate) fn snapshot(state: &SharedState) -> Result<Snapshot, String> {
    require_enabled(state)?;
    let known = known_accounts(state);
    with_progress(state, |progress| Ok(progress.snapshot(&known)))
}

fn change(
    app: &tauri::AppHandle,
    state: &SharedState,
    known: &[KnownAccount],
    change: impl Fn(&mut Document),
) -> Result<Snapshot, String> {
    require_enabled(state)?;
    let (changed, snapshot) = with_progress(state, |progress| {
        Ok((progress.update(change)?, progress.snapshot(known)))
    })?;
    if changed {
        let _ = app.emit(PROGRESS_EVENT, &snapshot);
    }
    Ok(snapshot)
}

fn change_account(
    app: &tauri::AppHandle,
    state: &SharedState,
    account_id: &str,
    apply: impl Fn(&mut AccountProgress),
) -> Result<Snapshot, String> {
    require_enabled(state)?;
    let known = known_accounts(state);
    let stored = with_progress(state, |progress| {
        Ok(progress.document.accounts.contains_key(account_id))
    })?;
    if !stored && !known.iter().any(|account| account.id == account_id) {
        return Err("该账号已不存在，未作修改".into());
    }
    change(app, state, &known, |document| {
        document.change_account(account_id, &known, &apply);
    })
}

fn mark(marked: &mut BTreeSet<String>, ids: &[String], on: bool) {
    for id in ids {
        if on {
            marked.insert(id.clone());
        } else {
            marked.remove(id);
        }
    }
}

pub(crate) fn set_completed(
    app: &tauri::AppHandle,
    state: &SharedState,
    account_id: &str,
    ids: Vec<String>,
    completed: bool,
) -> Result<Snapshot, String> {
    validate_ids(&ids)?;
    change_account(app, state, account_id, |progress| {
        mark(&mut progress.completed, &ids, completed);
    })
}

pub(crate) fn set_wanted(
    app: &tauri::AppHandle,
    state: &SharedState,
    account_id: &str,
    ids: Vec<String>,
    wanted: bool,
) -> Result<Snapshot, String> {
    validate_ids(&ids)?;
    change_account(app, state, account_id, |progress| {
        mark(&mut progress.wanted, &ids, wanted);
    })
}

fn apply_rune_changes(runes: &mut BTreeMap<u8, u16>, changes: &BTreeMap<u8, i32>) {
    for (rune, change) in changes {
        let current = i32::from(runes.get(rune).copied().unwrap_or_default());
        let count = current.saturating_add(*change).clamp(0, MAX_RUNES);
        match u16::try_from(count) {
            Ok(count) if count > 0 => runes.insert(*rune, count),
            _ => runes.remove(rune),
        };
    }
}

/// Takes differences, so quick clicks cannot overwrite each other's result.
pub(crate) fn add_runes(
    app: &tauri::AppHandle,
    state: &SharedState,
    account_id: &str,
    changes: BTreeMap<u8, i32>,
) -> Result<Snapshot, String> {
    if !changes.keys().all(|rune| RUNE_NUMBERS.contains(rune)) {
        return Err("符文编号无效，未作修改".into());
    }
    change_account(app, state, account_id, |progress| {
        apply_rune_changes(&mut progress.runes, &changes);
    })
}

pub(crate) fn replace_completed(
    app: &tauri::AppHandle,
    state: &SharedState,
    account_id: &str,
    ids: Vec<String>,
) -> Result<Snapshot, String> {
    validate_ids(&ids)?;
    change_account(app, state, account_id, |progress| {
        progress.completed = ids.iter().cloned().collect();
    })
}

pub(crate) fn set_always_on_top(
    app: &tauri::AppHandle,
    state: &SharedState,
    enabled: bool,
) -> Result<Snapshot, String> {
    require_enabled(state)?;
    if let Some(window) = app.get_webview_window(WINDOW_LABEL) {
        window
            .set_always_on_top(enabled)
            .map_err(|error| format!("设置窗口置顶失败：{error}"))?;
    }
    change(app, state, &known_accounts(state), |document| {
        document.always_on_top = enabled;
    })
}

/// The caption must stay reachable, otherwise the window cannot be moved back.
fn caption_reachable(bounds: WindowBounds, area: WindowBounds) -> bool {
    const CAPTION_WIDTH: i64 = 120;
    const CAPTION_HEIGHT: i64 = 40;
    let left = i64::from(bounds.x).max(i64::from(area.x));
    let right = (i64::from(bounds.x) + i64::from(bounds.width))
        .min(i64::from(area.x) + i64::from(area.width));
    let top = i64::from(bounds.y);
    right - left >= CAPTION_WIDTH
        && top >= i64::from(area.y) - 8
        && top <= i64::from(area.y) + i64::from(area.height) - CAPTION_HEIGHT
}

/// Limits the size to the monitor: the last one used may have been larger.
fn fit_bounds(bounds: WindowBounds, areas: &[WindowBounds]) -> Option<WindowBounds> {
    let area = areas
        .iter()
        .find(|area| caption_reachable(bounds, **area))?;
    Some(WindowBounds {
        width: bounds.width.min(area.width),
        height: bounds.height.min(area.height),
        ..bounds
    })
}

fn restore_bounds(window: &tauri::WebviewWindow, bounds: WindowBounds) {
    let areas: Vec<WindowBounds> = window
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|monitor| {
            let area = monitor.work_area();
            WindowBounds {
                x: area.position.x,
                y: area.position.y,
                width: area.size.width,
                height: area.size.height,
            }
        })
        .collect();
    if let Some(bounds) = fit_bounds(bounds, &areas) {
        // Position first: crossing to a monitor with another scale resizes the window.
        let _ = window.set_position(PhysicalPosition::new(bounds.x, bounds.y));
        let _ = window.set_size(PhysicalSize::new(bounds.width, bounds.height));
    }
}

fn remember_bounds(window: &tauri::WebviewWindow) {
    if window.is_maximized().unwrap_or(true) || window.is_minimized().unwrap_or(true) {
        return;
    }
    if let (Ok(position), Ok(size)) = (window.outer_position(), window.inner_size()) {
        if size.width > 0 && size.height > 0 {
            *OPEN_BOUNDS.lock() = Some(WindowBounds {
                x: position.x,
                y: position.y,
                width: size.width,
                height: size.height,
            });
        }
    }
}

fn save_bounds(state: &SharedState) {
    let Some(bounds) = OPEN_BOUNDS.lock().take() else {
        return;
    };
    if let Err(error) = with_progress(state, |progress| {
        progress.update(|document| document.window = Some(bounds))
    }) {
        crate::logger::log_msg(
            "WARN",
            "RunewordTracker",
            &format!("保存符文之语窗口位置失败: {error}"),
        );
    }
}

/// Must run off the main thread: creating a WebView waits for the event loop.
pub(crate) fn open_window(app: &tauri::AppHandle, state: &SharedState) -> Result<(), String> {
    // Shared with `stop`, so a module removed meanwhile cannot leave a window behind.
    let _operation = state.optional_window_operations.lock();
    require_enabled(state)?;
    let window = match app.get_webview_window(WINDOW_LABEL) {
        Some(window) => window,
        None => {
            let document = with_progress(state, |progress| Ok(progress.document.clone()))?;
            let config = app
                .config()
                .app
                .windows
                .iter()
                .find(|config| config.label == WINDOW_LABEL)
                .ok_or("缺少符文之语窗口配置")?;
            let window = WebviewWindowBuilder::from_config(app, config)
                .and_then(|builder| builder.always_on_top(document.always_on_top).build())
                .map_err(|error| format!("打开符文之语窗口失败：{error}"))?;
            if let Some(bounds) = document.window {
                restore_bounds(&window, bounds);
            }
            let observed = window.clone();
            window.on_window_event(move |event| match event {
                WindowEvent::Moved(_) | WindowEvent::Resized(_) => remember_bounds(&observed),
                WindowEvent::CloseRequested { .. } => {
                    let app = observed.app_handle().clone();
                    // Never wait for the disk on the event loop.
                    std::thread::spawn(move || save_bounds(app.state::<SharedState>().inner()));
                }
                _ => {}
            });
            window
        }
    };
    let _ = window.unminimize();
    window
        .show()
        .and_then(|()| window.set_focus())
        .map_err(|error| format!("显示符文之语窗口失败：{error}"))
}

pub(crate) struct RunewordTrackerCapability {
    app: tauri::AppHandle,
}

impl RunewordTrackerCapability {
    pub(crate) fn install(app: &tauri::AppHandle) -> Arc<Self> {
        Arc::new(Self { app: app.clone() })
    }
}

impl CapabilityDriver for RunewordTrackerCapability {
    fn start(&self) -> Result<(), CapabilityFailure> {
        Ok(())
    }

    fn stop(&self) -> Result<(), CapabilityFailure> {
        let state = self.app.state::<SharedState>();
        let _operation = state.optional_window_operations.lock();
        if let Some(window) = self.app.get_webview_window(WINDOW_LABEL) {
            save_bounds(state.inner());
            window.destroy().map_err(|error| {
                CapabilityFailure::new("window-destroy-failed", error.to_string())
            })?;
        }
        Ok(())
    }

    fn health(&self) -> CapabilityHealth {
        CapabilityHealth::Healthy
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestDirectory(std::path::PathBuf);
    impl TestDirectory {
        fn new() -> Self {
            let path =
                std::env::temp_dir().join(format!("d2rhub-runewords-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }
        fn open(&self) -> Progress {
            Progress::open(self.0.to_str().unwrap()).unwrap()
        }
    }
    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn accounts(names: &[&str]) -> Vec<KnownAccount> {
        names
            .iter()
            .map(|name| KnownAccount {
                id: name.to_lowercase(),
                name: name.to_string(),
            })
            .collect()
    }

    fn complete(progress: &mut Progress, account: &str, id: &str) -> bool {
        let known = accounts(&["Sorc", "Barb"]);
        progress
            .update(|document| {
                document.change_account(account, &known, |progress| {
                    progress.completed.insert(id.to_string());
                });
            })
            .unwrap()
    }

    /// (name, removed, completed) of every listed account.
    fn listed(progress: &Progress, known: &[&str]) -> Vec<(String, bool, Vec<String>)> {
        progress
            .snapshot(&accounts(known))
            .accounts
            .into_iter()
            .map(|account| {
                let completed = account.completed.into_iter().collect();
                (account.name, account.removed, completed)
            })
            .collect()
    }

    fn row(name: &str, removed: bool, completed: &[&str]) -> (String, bool, Vec<String>) {
        let completed = completed.iter().map(|id| id.to_string()).collect();
        (name.to_string(), removed, completed)
    }

    #[test]
    fn each_account_keeps_its_own_progress_after_reopening() {
        let directory = TestDirectory::new();
        let mut progress = directory.open();
        assert!(complete(&mut progress, "sorc", "Enigma"));
        assert!(complete(&mut progress, "barb", "Grief"));
        assert!(complete(&mut progress, "barb", "kings grace"));
        let revision = progress.revision;
        assert!(!complete(&mut progress, "sorc", "Enigma"));
        assert_eq!(progress.revision, revision);

        assert_eq!(
            listed(&directory.open(), &["Barb", "Sorc", "New"]),
            [
                row("Barb", false, &["Grief", "kings grace"]),
                row("Sorc", false, &["Enigma"]),
                row("New", false, &[]),
            ]
        );
    }

    #[test]
    fn a_deleted_account_keeps_its_progress_until_it_is_cleared() {
        let directory = TestDirectory::new();
        let mut progress = directory.open();
        complete(&mut progress, "sorc", "Enigma");
        complete(&mut progress, "barb", "Grief");
        assert_eq!(
            listed(&progress, &["Barb"]),
            [
                row("Barb", false, &["Grief"]),
                row("Sorc", true, &["Enigma"])
            ]
        );

        let known = accounts(&["Barb"]);
        progress
            .update(|document| {
                document.change_account("sorc", &known, |progress| progress.completed.clear());
            })
            .unwrap();
        assert_eq!(
            listed(&progress, &["Barb"]),
            [row("Barb", false, &["Grief"])]
        );
    }

    #[test]
    fn plans_and_runes_are_kept_per_account_and_older_files_still_load() {
        // Written by the first version of this module.
        let old: Document = serde_json::from_str(
            r#"{"accounts":{"sorc":{"name":"Sorc","completed":["Enigma"]}},"always_on_top":true}"#,
        )
        .unwrap();
        assert!(old.accounts["sorc"].wanted.is_empty() && old.accounts["sorc"].runes.is_empty());

        let directory = TestDirectory::new();
        let mut progress = directory.open();
        let known = accounts(&["Sorc", "Barb"]);
        let plan = |document: &mut Document| {
            document.change_account("barb", &known, |progress| {
                mark(&mut progress.wanted, &["Grief".to_string()], true);
                apply_rune_changes(&mut progress.runes, &BTreeMap::from([(28, 2), (8, 5)]));
            });
        };
        progress.update(plan).unwrap();
        let reopened = directory.open().snapshot(&known).accounts;
        assert!(reopened[0].wanted.is_empty() && reopened[0].runes.is_empty());
        assert_eq!(reopened[1].wanted, BTreeSet::from(["Grief".to_string()]));
        assert_eq!(reopened[1].runes, BTreeMap::from([(8, 5), (28, 2)]));
        assert!(reopened[1].completed.is_empty());

        // Without completed runewords there is nothing to show for a deleted account.
        assert_eq!(listed(&progress, &["Sorc"]), [row("Sorc", false, &[])]);
    }

    #[test]
    fn rune_counts_change_by_differences_within_limits() {
        let mut runes = BTreeMap::new();
        for change in [1, 1, 1, -1] {
            apply_rune_changes(&mut runes, &BTreeMap::from([(30, change)]));
        }
        assert_eq!(runes, BTreeMap::from([(30, 2)]));
        apply_rune_changes(&mut runes, &BTreeMap::from([(30, -9), (1, i32::MAX)]));
        assert_eq!(runes, BTreeMap::from([(1, 999)]));
        // Rune numbers arrive from the window as JSON object keys.
        let changes: BTreeMap<u8, i32> =
            serde_json::from_value(serde_json::json!({ "31": -1 })).unwrap();
        assert_eq!(changes, BTreeMap::from([(31, -1)]));
    }

    #[test]
    fn a_change_from_a_stale_generation_keeps_both_edits() {
        let directory = TestDirectory::new();
        let mut first = directory.open();
        let mut second = directory.open();
        assert!(complete(&mut first, "sorc", "Enigma"));
        assert!(complete(&mut second, "sorc", "Grief"));
        let expected = [row("Sorc", false, &["Enigma", "Grief"])];
        assert_eq!(listed(&second, &["Sorc"]), expected);
        assert_eq!(listed(&directory.open(), &["Sorc"]), expected);
    }

    #[test]
    fn window_bounds_and_progress_do_not_overwrite_each_other() {
        let directory = TestDirectory::new();
        let mut progress = directory.open();
        let bounds = WindowBounds {
            x: -1200,
            y: 40,
            width: 900,
            height: 700,
        };
        progress
            .update(|document| document.window = Some(bounds))
            .unwrap();
        complete(&mut progress, "sorc", "Enigma");
        let reopened = directory.open();
        assert_eq!(reopened.document.window, Some(bounds));
        assert_eq!(
            listed(&reopened, &["Sorc"]),
            [row("Sorc", false, &["Enigma"])]
        );
    }

    #[test]
    fn only_catalogue_shaped_ids_are_accepted() {
        let ids = |values: &[&str]| values.iter().map(|id| id.to_string()).collect::<Vec<_>>();
        assert!(validate_ids(&ids(&["Enigma", "Spirit_sw", "ancients pledge"])).is_ok());
        assert!(validate_ids(&[]).is_ok());
        for invalid in ["", "../secret", "谜团", "a\"b"] {
            assert!(validate_ids(&ids(&[invalid])).is_err(), "{invalid}");
        }
        assert!(validate_ids(&["a".repeat(MAX_ID_LENGTH + 1)]).is_err());
        assert!(validate_ids(&vec!["Enigma".to_string(); MAX_COMPLETED + 1]).is_err());
    }

    #[test]
    fn a_window_is_restored_only_where_its_caption_can_be_reached() {
        let area = WindowBounds {
            x: 0,
            y: 0,
            width: 1920,
            height: 1040,
        };
        let at = |x, y| WindowBounds {
            x,
            y,
            width: 900,
            height: 700,
        };
        assert!(caption_reachable(at(100, 100), area));
        assert!(caption_reachable(at(-7, 0), area));
        assert!(caption_reachable(at(1700, 900), area));
        assert!(!caption_reachable(at(-1920, 100), area));
        assert!(!caption_reachable(at(1850, 100), area));
        assert!(!caption_reachable(at(100, -200), area));
        assert!(!caption_reachable(at(100, 1030), area));
        assert_eq!(fit_bounds(at(100, 100), &[area]), Some(at(100, 100)));
        assert_eq!(fit_bounds(at(-1920, 100), &[area]), None);
    }

    #[test]
    fn a_restored_window_is_never_larger_than_its_monitor() {
        let area = WindowBounds {
            x: 0,
            y: 0,
            width: 1280,
            height: 680,
        };
        let saved = WindowBounds {
            x: 40,
            y: 30,
            width: 2400,
            height: 65_496,
        };
        assert_eq!(
            fit_bounds(saved, &[area]),
            Some(WindowBounds {
                width: 1280,
                height: 680,
                ..saved
            })
        );
    }
}
