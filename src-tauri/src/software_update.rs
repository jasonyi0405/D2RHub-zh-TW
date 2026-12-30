use crate::{
    application::task_runtime::{TaskRequest, TaskState},
    downloads::{self, Payload},
    edition_update::{self, Latest},
    state::SharedState,
};
use serde::Serialize;
use std::{fs, path::PathBuf};

fn verify_installer(path: &std::path::Path, payload: &Payload) -> Result<(), String> {
    downloads::verify(path, payload)?;
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows::core::PCWSTR;
        use windows::Win32::Storage::FileSystem::{
            GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, VS_FIXEDFILEINFO,
        };
        let name: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        // These APIs only read the PE version resource; the installer is not run.
        let size = unsafe { GetFileVersionInfoSizeW(PCWSTR(name.as_ptr()), None) };
        if size == 0 || size > 1024 * 1024 {
            return Err("安装程序缺少有效的 Windows 版本信息".into());
        }
        let mut buffer = vec![0u8; size as usize];
        unsafe { GetFileVersionInfoW(PCWSTR(name.as_ptr()), 0, size, buffer.as_mut_ptr().cast()) }
            .map_err(|e| e.to_string())?;
        let root = [92u16, 0];
        let mut pointer = std::ptr::null_mut();
        let mut length = 0;
        if !unsafe {
            VerQueryValueW(
                buffer.as_ptr().cast(),
                PCWSTR(root.as_ptr()),
                &mut pointer,
                &mut length,
            )
        }
        .as_bool()
            || pointer.is_null()
            || (length as usize) < std::mem::size_of::<VS_FIXEDFILEINFO>()
        {
            return Err("无法读取安装程序的实际版本".into());
        }
        let start = buffer.as_ptr() as usize;
        let position = pointer as usize;
        if position < start
            || position
                .checked_add(std::mem::size_of::<VS_FIXEDFILEINFO>())
                .is_none_or(|end| end > start + buffer.len())
        {
            return Err("安装程序的版本信息损坏".into());
        }
        let info = unsafe { std::ptr::read_unaligned(pointer.cast::<VS_FIXEDFILEINFO>()) };
        let expected = semver::Version::parse(&payload.version).map_err(|e| e.to_string())?;
        let actual = (
            u64::from(info.dwFileVersionMS >> 16),
            u64::from(info.dwFileVersionMS & 65535),
            u64::from(info.dwFileVersionLS >> 16),
        );
        if info.dwSignature != 0xFEEF04BD
            || info.dwFileVersionLS & 65535 != 0
            || actual != (expected.major, expected.minor, expected.patch)
        {
            return Err("安装程序内的版本和发布信息不一致，已停止安装".into());
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        Err("此安装程序仅支持 Windows".into())
    }
}

#[derive(Serialize)]
pub struct SoftwareUpdate {
    pub version: String,
    pub available: bool,
    pub downloaded: bool,
    pub url: String,
}

// Only a release read from GitHub during this process may authorize installation.
static LATEST: tokio::sync::Mutex<Option<Latest>> = tokio::sync::Mutex::const_new(None);

async fn latest_release(refresh: bool) -> Result<Latest, String> {
    let mut known = LATEST.lock().await;
    if refresh || known.is_none() {
        *known = Some(edition_update::latest().await?);
    }
    known
        .clone()
        .ok_or_else(|| "这个更新已经有变化，请重新检查更新".into())
}

/// The installer the user agreed to, as long as it is still the latest one.
fn agreed_installer(latest: &Latest, version: &str) -> Result<Payload, String> {
    latest
        .installer
        .clone()
        .filter(|_| latest.name() == version && latest.is_newer())
        .ok_or_else(|| "这个更新已经有变化，请重新检查更新".into())
}

fn installer_path(app: &tauri::AppHandle, revision: &str, p: &Payload) -> Result<PathBuf, String> {
    Ok(downloads::cache_root(app)?.join("installers").join(format!(
        "D2RHub-{}-zh-TW-{revision}-{}-setup.exe",
        p.version,
        &p.sha256[..12]
    )))
}

#[tauri::command]
pub async fn check_software_update(app: tauri::AppHandle) -> Result<SoftwareUpdate, String> {
    let latest = latest_release(true).await?;
    let version = latest.name();
    let downloaded = match &latest.installer {
        Some(p) => verify_installer(&installer_path(&app, &version, p)?, p).is_ok(),
        None => false,
    };
    Ok(SoftwareUpdate {
        available: latest.is_newer(),
        downloaded,
        url: latest.page,
        version,
    })
}

#[tauri::command]
pub async fn download_software_update(
    app: tauri::AppHandle,
    state: tauri::State<'_, SharedState>,
    version: String,
) -> Result<(), String> {
    let latest = latest_release(false).await?;
    let p = &agreed_installer(&latest, &version)?;
    let path = installer_path(&app, &version, p)?;
    fs::create_dir_all(path.parent().ok_or("下载目录无效")?).map_err(|e| e.to_string())?;
    let task = state
        .tasks()
        .begin(
            TaskRequest::new("software-update-download")
                .for_subject(&version)
                .with_conflict_key("software-update-download")
                .non_retryable()
                .with_initial_status("download", "准备下载安装程序"),
        )
        .map_err(|e| e.to_string())?;
    let temp = path.with_extension(format!("{}.part", uuid::Uuid::new_v4()));
    let result = async {
        if verify_installer(&path, p).is_ok() {
            return Ok(());
        }
        downloads::download_edition_installer(p, &temp, &task, 95).await?;
        verify_installer(&temp, p)?;
        if task.cancellation_requested() {
            return Err("下载已取消".into());
        }
        if path.exists() {
            crate::infrastructure::durable_fs::durable_sibling_replace(&temp, &path)
        } else {
            crate::infrastructure::durable_fs::durable_sibling_rename(&temp, &path)
        }
        .map_err(|e| e.to_string())
    }
    .await;
    let _ = fs::remove_file(&temp);
    match &result {
        Ok(()) => {
            let _ = task.succeed("下载完成，点击安装");
        }
        Err(e) if task.cancellation_requested() => {
            let _ = task.cancelled(e);
        }
        Err(e) => {
            let _ = task.fail("software-download-failed", e);
        }
    }
    result
}

#[tauri::command]
pub async fn launch_downloaded_update(
    app: tauri::AppHandle,
    state: tauri::State<'_, SharedState>,
    version: String,
) -> Result<(), String> {
    let latest = latest_release(false).await?;
    let p = &agreed_installer(&latest, &version)?;
    if state
        .tasks()
        .snapshots()
        .iter()
        .any(|t| t.state == TaskState::Running)
    {
        return Err("还有后台任务在进行，请等它结束后再安装更新".into());
    }
    let path = installer_path(&app, &version, p)?;
    let locked = crate::infrastructure::verified_file::LockedFile::open(&path)
        .map_err(|e| format!("找不到已下载的安装程序，请重新下载：{e}"))?;
    verify_installer(&locked.path, p)?;
    std::process::Command::new(&locked.path)
        .spawn()
        .map_err(|e| e.to_string())?;
    app.exit(0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn payload() -> Payload {
        Payload {
            version: "1.0.9".into(),
            size: 1,
            sha256: "a".repeat(64),
            mirrors: vec![],
        }
    }

    #[test]
    fn only_the_agreed_newer_revision_can_be_downloaded_or_installed() {
        let latest = |revision, installer| Latest {
            revision,
            page: String::new(),
            installer,
        };
        let newer = latest(9999, Some(payload()));
        assert!(agreed_installer(&newer, "r9999").is_ok());
        assert!(agreed_installer(&newer, "r9998").is_err());
        assert!(agreed_installer(&latest(1, Some(payload())), "r1").is_err());
        assert!(agreed_installer(&latest(9999, None), "r9999").is_err());
    }

    #[test]
    #[ignore = "Downloads the latest public installer of this edition"]
    fn live_installer_downloads_and_passes_every_check() {
        let folder = std::env::temp_dir().join(format!("d2rhub-update-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join("setup.exe");
        tauri::async_runtime::block_on(async {
            let latest = edition_update::latest().await.unwrap();
            let p = latest.installer.clone().unwrap();
            println!("{} {} {} bytes", latest.name(), p.mirrors[0].url, p.size);
            let runtime = crate::application::task_runtime::TaskRuntime::new(4);
            let task = runtime
                .begin(TaskRequest::new("software-update-download"))
                .unwrap();
            downloads::download_edition_installer(&p, &path, &task, 95)
                .await
                .unwrap();
            verify_installer(&path, &p).unwrap();
            let mut other = p.clone();
            other.version = "99.99.99".into();
            assert!(verify_installer(&path, &other).is_err());
            other = p;
            other.sha256 = "0".repeat(64);
            assert!(verify_installer(&path, &other).is_err());
        });
        fs::remove_dir_all(folder).unwrap();
    }
    #[test]
    #[ignore = "Set D2RHUB_TEST_INSTALLER and D2RHUB_TEST_INSTALLER_VERSION to a real NSIS build"]
    fn actual_installer_version_must_match_manifest() {
        let path = PathBuf::from(std::env::var("D2RHUB_TEST_INSTALLER").unwrap());
        let mut payload = Payload {
            version: std::env::var("D2RHUB_TEST_INSTALLER_VERSION").unwrap(),
            size: fs::metadata(&path).unwrap().len(),
            sha256: downloads::digest(&path).unwrap(),
            mirrors: vec![],
        };
        verify_installer(&path, &payload).unwrap();
        payload.version = "99.99.99".into();
        assert!(verify_installer(&path, &payload).is_err());
    }
}
