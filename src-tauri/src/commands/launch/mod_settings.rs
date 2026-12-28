use std::fs;
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};

use crate::domain::mod_arguments::active_mod_name;
use crate::error::AppError;
use crate::mod_catalog::metadata_is_link_or_reparse_point;

pub(super) fn settings_path(
    game_directory: &Path,
    saved_games: &Path,
    arguments: &str,
    create_directories: bool,
) -> Result<PathBuf, AppError> {
    let root_settings = saved_games.join("Settings.json");
    let Some(name) = active_mod_name(arguments).map_err(AppError::ConfigReadError)? else {
        return Ok(root_settings);
    };
    let mpq = game_directory
        .join("mods")
        .join(&name)
        .join(format!("{name}.mpq"));
    // A packed MPQ has no directly readable modinfo.json. Keep the edition's
    // existing settings behavior when the Mod does not expose a save path.
    if !mpq.is_dir() {
        return Ok(root_settings);
    }
    let info_path = mpq.join("modinfo.json");
    let read = |error: &dyn std::fmt::Display| {
        AppError::LaunchSettingsVerification(format!(
            "无法读取方案 Mod 的存档配置 ({}): {error}",
            info_path.display()
        ))
    };
    let file = match fs::File::open(&info_path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(root_settings),
        Err(error) => return Err(read(&error)),
    };
    const MAX_METADATA_BYTES: u64 = 64 * 1024;
    let mut text = String::new();
    file.take(MAX_METADATA_BYTES + 1)
        .read_to_string(&mut text)
        .map_err(|error| read(&error))?;
    if text.len() as u64 > MAX_METADATA_BYTES {
        return Err(AppError::LaunchSettingsVerification(format!(
            "方案 Mod 的存档配置过大：{}",
            info_path.display()
        )));
    }
    let metadata: serde_json::Map<String, serde_json::Value> =
        json5::from_str(text.trim_start_matches('\u{feff}')).map_err(|error| read(&error))?;
    let Some(save_path) = metadata.get("savepath") else {
        return Ok(root_settings);
    };
    let relative = save_path
        .as_str()
        .and_then(saved_games_relative_directory)
        .ok_or_else(|| {
            AppError::LaunchSettingsVerification(format!(
                "方案 Mod 的存档路径无效：{}",
                info_path.display()
            ))
        })?;
    if relative.as_os_str().is_empty() {
        return Ok(root_settings);
    }
    checked_settings_path(saved_games, &relative, create_directories).map_err(|error| {
        AppError::LaunchSettingsVerification(format!(
            "无法使用方案 Mod 的存档目录 ({}): {error}",
            saved_games.join(relative).display()
        ))
    })
}

fn saved_games_relative_directory(save_path: &str) -> Option<PathBuf> {
    if save_path.is_empty() {
        return Some(PathBuf::new());
    }
    let mut relative = PathBuf::from("mods");
    // D2R resolves the savepath against Saved Games/<edition>/mods.
    // Accept "../" for the edition root and never descend outside it.
    let normalized = save_path.replace('\\', "/");
    for component in Path::new(&normalized).components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir if relative.pop() => {}
            Component::Normal(name) => {
                let name = name.to_str()?;
                if name.ends_with(['.', ' '])
                    || name.contains([':', '*', '?', '"', '<', '>', '|', '\0'])
                {
                    return None;
                }
                relative.push(name);
            }
            _ => return None,
        }
    }
    Some(relative)
}

fn checked_settings_path(saved_games: &Path, relative: &Path, create: bool) -> io::Result<PathBuf> {
    let mut directory = fs::canonicalize(saved_games)?;
    for name in relative {
        directory.push(name);
        let metadata = match fs::symlink_metadata(&directory) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                if !create {
                    continue;
                }
                match fs::create_dir(&directory) {
                    Ok(()) => {}
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                    Err(error) => return Err(error),
                }
                fs::symlink_metadata(&directory)?
            }
            Err(error) => return Err(error),
        };
        if !metadata.is_dir() || metadata_is_link_or_reparse_point(&metadata) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
    }
    let path = directory.join("Settings.json");
    match fs::symlink_metadata(&path) {
        Ok(metadata) if !metadata.is_file() || metadata_is_link_or_reparse_point(&metadata) => {
            Err(io::ErrorKind::InvalidInput.into())
        }
        Ok(_) => Ok(path),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(path),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn savepaths_resolve_inside_the_edition_root() {
        for (save_path, expected) in [
            ("mini/", "mods/mini"),
            ("./Mini\\Local/", "mods/Mini/Local"),
            ("../", ""),
        ] {
            assert_eq!(
                saved_games_relative_directory(save_path),
                Some(PathBuf::from(
                    expected.replace('/', std::path::MAIN_SEPARATOR_STR)
                ))
            );
        }
        for path in [
            "../../outside",
            "mini/../../../other",
            "C:/outside",
            "/outside",
            "mini:stream",
        ] {
            assert_eq!(saved_games_relative_directory(path), None, "{path}");
        }
    }

    #[test]
    fn preflight_leaves_save_directories_uncreated_and_launch_creates_the_declared_path() {
        let root =
            std::env::temp_dir().join(format!("d2rhub-mod-settings-{}", uuid::Uuid::new_v4()));
        let saved_games = root.join("saves");
        let game = root.join("game");
        let mpq = game.join("mods/mini/mini.mpq");
        fs::create_dir_all(&saved_games).unwrap();
        fs::create_dir_all(&mpq).unwrap();
        let info = mpq.join("modinfo.json");
        fs::write(&info, b"{\"savepath\":\"Custom/Saves/\"}").unwrap();
        let args = "-mod mini -txt";
        let staged_path = settings_path(&game, &saved_games, args, false).unwrap();
        assert!(staged_path.ends_with(Path::new("mods").join("Custom/Saves/Settings.json")));
        assert!(!saved_games.join("mods").exists());
        assert_eq!(
            settings_path(&game, &saved_games, args, true).unwrap(),
            staged_path
        );
        assert!(staged_path.parent().unwrap().is_dir());
        assert!(!staged_path.exists());
        fs::write(&info, b"{\"savepath\":\"../../outside/\"}").unwrap();
        assert!(settings_path(&game, &saved_games, args, true).is_err());
        assert!(!root.join("outside").exists());
        fs::remove_dir_all(root).unwrap();
    }
}
