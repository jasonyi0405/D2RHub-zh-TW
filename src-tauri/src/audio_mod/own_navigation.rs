//! Navigation that the user exported with D2RNavBuilder, taken from a folder.
//!
//! Only a copy is ever used: the folder stays as it is and nothing in it runs.
use super::{nav_catalog, NavMode, TemporaryDirectory};
use crate::capabilities::game_overlay::sidecar::Sidecar;
use serde::Serialize;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

const PACKAGE: &str = "D2RNav.mpq";
/// Real exports have 136 to 158 files and 37 to 100 MB.
const MAX_FILES: usize = 1_000;
const MAX_BYTES: u64 = 256 * 1024 * 1024;
const OVERLAY: &str = "data/global/ui/layouts/d2rnavoverlayhd.json";
const OVERLAY_PARTS: [&str; 4] = [
    "data/global/ui/layouts/hudpanelhd.json",
    "data/global/ui/layouts/controller/hudpanelhd.json",
    "data/hd/global/ui/panel/hud_02/navwatch_full.sprite",
    "data/hd/global/ui/panel/hud_02/navwatch_full.lowend.sprite",
];

/// Where the navigation of a processed Mod comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Source {
    /// What the Mod already uses; the official package for a new one.
    Keep,
    Official,
    Folder(PathBuf),
}

impl Source {
    pub(super) fn parse(text: Option<&str>) -> Result<Self, String> {
        match text.map(str::trim) {
            None => Ok(Self::Keep),
            Some("official") => Ok(Self::Official),
            Some(folder) if Path::new(folder).is_absolute() => Ok(Self::Folder(folder.into())),
            Some(_) => Err("请选择 D2RNavBuilder 导出的文件夹".into()),
        }
    }
}

/// The navigation chosen for one build, checked before anything is generated.
#[derive(Default)]
pub(super) enum Package {
    #[default]
    Keep,
    Official,
    Own(Staged),
}

impl Package {
    /// The folder and what it held, to be remembered once the Mod is finished.
    pub(super) fn origin(&self) -> Option<(String, PathBuf)> {
        match self {
            Self::Own(staged) => Some((staged.found.version.clone(), staged.folder.clone())),
            Self::Keep | Self::Official => None,
        }
    }
}

/// A checked copy of the user's folder.
pub(super) struct Staged {
    stage: TemporaryDirectory,
    folder: PathBuf,
    found: Found,
}

/// What a folder holds, without its path.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Found {
    /// Stands in for a version, which an export does not name.
    version: String,
    overlay: bool,
    files: usize,
}

impl Staged {
    pub(super) fn version(&self) -> &str {
        &self.found.version
    }

    /// An export without the overlay can only draw on the minimap; the other
    /// modes cannot be told apart and are the user's word.
    pub(super) fn fits(&self, mode: NavMode) -> Result<(), String> {
        match (self.found.overlay, mode) {
            (false, NavMode::Full | NavMode::Head | NavMode::Feet) => {
                Err("这个 D2RNav 文件夹没有叠加层，只能使用小地图模式".into())
            }
            (true, NavMode::Map | NavMode::MapWalk) => {
                Err("这个 D2RNav 文件夹带有叠加层，不能使用小地图模式".into())
            }
            _ => Ok(()),
        }
    }

    /// Named like an official package, so the processor labels it by its content.
    pub(super) fn into_package(
        self,
        mode: NavMode,
    ) -> Result<(TemporaryDirectory, PathBuf), String> {
        self.fits(mode)?;
        let base = self.stage.path().join(format!("v{}", self.found.version));
        std::fs::create_dir(&base).map_err(|error| error.to_string())?;
        let directory = base.join(format!("{mode:?}"));
        std::fs::rename(self.stage.path().join(PACKAGE), &directory)
            .map_err(|error| error.to_string())?;
        Ok((self.stage, directory))
    }
}

/// Labels of user folders start like this instead of with a number.
pub(super) fn is_own(version: &str) -> bool {
    version.starts_with("custom-")
}

/// Copies the folder and checks the copy.
pub(super) fn stage(folder: &Path) -> Result<Staged, String> {
    let stage = TemporaryDirectory::create(
        std::env::temp_dir().join(format!("d2rhub-nav-{}", uuid::Uuid::new_v4())),
    )?;
    let found = examine(folder, Some(&stage.path().join(PACKAGE)))?;
    Ok(Staged {
        stage,
        folder: folder.to_path_buf(),
        found,
    })
}

/// Accepts the exported folder, the `D2RNav` in it or the `D2RNav.mpq` in that.
fn package(folder: &Path) -> Result<PathBuf, String> {
    if !folder.is_dir() {
        return Err(format!("找不到 D2RNav 文件夹：{}", folder.display()));
    }
    let itself = folder
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case(PACKAGE));
    let mut steps = vec![folder.to_path_buf()];
    if !itself {
        steps.push(folder.join(PACKAGE));
        if !steps[1].is_dir() {
            steps[1] = folder.join("D2RNav");
            steps.push(steps[1].join(PACKAGE));
        }
    }
    for step in &steps {
        if !step.is_dir() {
            return Err("这个文件夹里没有 D2RNav.mpq，请选择 D2RNavBuilder 导出的文件夹".into());
        }
        no_link(step, step)?;
    }
    steps.pop().ok_or_else(|| "D2RNav".into())
}

fn no_link(root: &Path, path: &Path) -> Result<(), String> {
    crate::resource_install::no_links(path).map_err(|_| {
        let name = match relative(root, path) {
            name if name.is_empty() => path.display().to_string(),
            name => name,
        };
        format!("D2RNav 文件夹含有链接 {name}，不能使用")
    })
}

fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn is_supported(rel: &str) -> bool {
    let rel = rel.to_ascii_lowercase();
    if rel == "modinfo.json" {
        return true;
    }
    let extension = rel
        .rsplit('/')
        .next()
        .and_then(|name| name.rsplit_once('.'));
    rel.starts_with("data/")
        && extension.is_some_and(|(_, extension)| {
            matches!(
                extension,
                "bin" | "txt" | "json" | "sprite" | "dt1" | "particles"
            )
        })
}

/// Reads the whole folder once, so what is copied is what was checked.
fn examine(folder: &Path, copy_to: Option<&Path>) -> Result<Found, String> {
    let root = package(folder)?;
    let failed = |error: std::io::Error| format!("读取 D2RNav 文件夹失败：{}", error.kind());
    let mut files = Vec::new();
    let mut total = 0;
    let mut todo = vec![root.clone()];
    while let Some(directory) = todo.pop() {
        for entry in std::fs::read_dir(&directory).map_err(failed)? {
            let path = entry.map_err(failed)?.path();
            no_link(&root, &path)?;
            let metadata = std::fs::symlink_metadata(&path).map_err(failed)?;
            if metadata.is_dir() {
                todo.push(path);
                continue;
            }
            let rel = relative(&root, &path);
            if !metadata.is_file() || !is_supported(&rel) {
                return Err(format!("D2RNav 文件夹含有不支持的文件 {rel}"));
            }
            total += metadata.len();
            files.push((rel, path));
            if files.len() > MAX_FILES || total > MAX_BYTES {
                return Err("D2RNav 文件夹的文件太多或太大，不像 D2RNavBuilder 导出的结果".into());
            }
        }
    }
    files.sort_by_key(|(rel, _)| rel.to_ascii_lowercase());
    let mut content = Sha256::new();
    let mut sizes = Map::new();
    let mut left = MAX_BYTES;
    for (rel, path) in &files {
        let mut bytes = Vec::new();
        let file = std::fs::File::open(path).map_err(failed)?;
        std::io::Read::read_to_end(&mut std::io::Read::take(file, left + 1), &mut bytes)
            .map_err(failed)?;
        left = left
            .checked_sub(bytes.len() as u64)
            .ok_or("D2RNav 文件夹的文件太多或太大，不像 D2RNavBuilder 导出的结果")?;
        if let Some(target) = copy_to {
            let target = target.join(rel);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent).map_err(failed)?;
            }
            std::fs::write(target, &bytes).map_err(failed)?;
        }
        let rel = rel.to_ascii_lowercase();
        if rel.starts_with("data/") {
            content.update(rel.as_bytes());
            content.update([0]);
            content.update(Sha256::digest(&bytes));
        }
        sizes.insert(rel, bytes.len().into());
    }
    let filled = |rel: &str| sizes.get(rel).and_then(Value::as_u64).unwrap_or(0) > 0;
    for name in super::nav_resource::SHADERS {
        if !filled(&format!("data/hd/shaders/{name}")) {
            return Err(format!("D2RNav 文件夹缺少着色器 {name}"));
        }
    }
    let overlay = sizes.contains_key(OVERLAY);
    if overlay {
        for rel in OVERLAY_PARTS {
            if !filled(rel) {
                let name = rel.trim_start_matches("data/");
                return Err(format!("D2RNav 文件夹缺少叠加层文件 {name}"));
            }
        }
    }
    let digest = format!("{:x}", content.finalize());
    Ok(Found {
        version: format!("custom-{}", &digest[..12]),
        overlay,
        files: files.len(),
    })
}

/// Which folder the user chose last, and which one each finished Mod was made from.
struct Folders(Sidecar);

impl Folders {
    const LAST: &'static str = "last_folder";
    const USED: &'static str = "folders";
    const KEPT: usize = 50;

    fn open(app_data: &Path) -> Result<Self, String> {
        Sidecar::open(app_data, "d2rnav", 1, |message| {
            crate::logger::log_msg("WARN", "D2RNav", message)
        })
        .map(Self)
        .map_err(|error| error.to_string())
    }

    fn last(&self) -> Option<&str> {
        self.0.payload().get(Self::LAST)?.as_str()
    }

    fn used(&self, version: &str) -> Option<&str> {
        self.0.payload().get(Self::USED)?.get(version)?.as_str()
    }

    fn save(&mut self, folder: &Path, version: Option<&str>) -> Result<(), String> {
        let folder = folder.to_string_lossy();
        let mut fields = Map::from_iter([(Self::LAST.to_string(), json!(folder))]);
        if let Some(version) = version {
            let mut used = match self.0.payload().get(Self::USED) {
                Some(Value::Object(used)) => used.clone(),
                _ => Map::new(),
            };
            if used.len() >= Self::KEPT {
                used.clear();
            }
            used.insert(version.into(), json!(folder));
            fields.insert(Self::USED.into(), used.into());
        }
        self.0.save(fields).map_err(|error| error.to_string())
    }
}

/// Not finding the folder again later is no reason to fail a finished Mod.
pub(super) fn remember(app_data: &Path, folder: &Path, version: Option<&str>) {
    let saved = Folders::open(app_data).and_then(|mut folders| folders.save(folder, version));
    if let Err(error) = saved {
        crate::logger::log_msg("WARN", "D2RNav", &format!("保存文件夹失败：{error}"));
    }
}

/// The folder a finished Mod was made from, whatever it holds by now.
fn recall(app_data: &Path, version: &str) -> Result<PathBuf, String> {
    let folders = Folders::open(app_data)?;
    let folder = folders.used(version).map(PathBuf::from);
    folder.ok_or_else(|| "找不到这个 Mod 原本使用的 D2RNav 文件夹，请重新选择".into())
}

/// Copies the folder again that a finished Mod was made from. The second value
/// tells whether it holds something else by now.
pub(super) fn stage_again(app_data: &Path, version: &str) -> Result<(Staged, bool), String> {
    let staged = stage(&recall(app_data, version)?)?;
    let changed = staged.version() != version;
    Ok((staged, changed))
}

/// The navigation label that a processing record names, if it is a user's own.
pub(super) fn of_record(document: &Value) -> Option<String> {
    let groups = crate::domain::mod_processing::parse_feature_groups(document).ok()?;
    nav_catalog::installed(&groups).filter(|version| is_own(version))
}

/// What the settings page shows below the folder.
#[derive(Debug, Serialize)]
pub struct NavigationFolder {
    folder: Option<String>,
    version: Option<String>,
    overlay: bool,
    files: usize,
    problem: Option<String>,
}

fn describe(app_data: &Path, folder: Option<String>, version: Option<String>) -> NavigationFolder {
    let chosen = folder.is_some();
    let folder = match (folder, version.filter(|version| is_own(version))) {
        (Some(folder), _) => Ok(Some(PathBuf::from(folder))),
        (None, Some(version)) => recall(app_data, &version).map(Some),
        (None, None) => Folders::open(app_data).map(|folders| folders.last().map(PathBuf::from)),
    };
    let mut result = NavigationFolder {
        folder: None,
        version: None,
        overlay: false,
        files: 0,
        problem: None,
    };
    match folder {
        Err(problem) => result.problem = Some(problem),
        Ok(None) => {}
        Ok(Some(folder)) => {
            result.folder = Some(folder.to_string_lossy().into_owned());
            match examine(&folder, None) {
                Err(problem) => result.problem = Some(problem),
                Ok(found) => {
                    result.version = Some(found.version);
                    result.overlay = found.overlay;
                    result.files = found.files;
                    if chosen {
                        remember(app_data, &folder, None);
                    }
                }
            }
        }
    }
    result
}

/// Checks a folder, or without one the folder of a processed Mod or the last used.
#[tauri::command]
pub async fn inspect_navigation_folder(
    state: tauri::State<'_, crate::state::SharedState>,
    folder: Option<String>,
    nav_version: Option<String>,
) -> Result<NavigationFolder, String> {
    let app_data = PathBuf::from(&state.app_data_dir);
    tokio::task::spawn_blocking(move || describe(&app_data, folder, nav_version))
        .await
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests;
