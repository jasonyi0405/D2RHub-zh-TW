//! This edition is updated from its own repository, not from the author's release index.
//! It only reports a newer revision and where to get it; nothing is downloaded or run.
use serde::{Deserialize, Serialize};
use std::time::Duration;

const REPO: &str = "jasonyi0405/D2RHub-zh-TW";
const BUILD_INFO: &str = include_str!("../../src/localization/buildInfo.json");
const MAX_RESPONSE: usize = 1024 * 1024;

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct EditionUpdate {
    pub version: String,
    pub available: bool,
    pub url: String,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
}

/// `r26` is 26. Anything else is not a revision of this edition.
fn revision_number(tag: &str) -> Option<u32> {
    let digits = tag.strip_prefix('r')?;
    digits
        .bytes()
        .all(|byte| byte.is_ascii_digit())
        .then(|| digits.parse().ok())?
}

fn current_revision() -> Option<u32> {
    let info: serde_json::Value = serde_json::from_str(BUILD_INFO).ok()?;
    revision_number(info["revision"].as_str()?.strip_prefix("zh-TW-")?)
}

fn evaluate(body: &[u8], current: Option<u32>) -> Result<EditionUpdate, String> {
    let unreadable = || "检查更新失败：看不懂 GitHub 返回的发布信息".to_string();
    let release: Release = serde_json::from_slice(body).map_err(|_| unreadable())?;
    let latest = revision_number(&release.tag_name).ok_or_else(unreadable)?;
    let current = current.ok_or_else(unreadable)?;
    // A release without its installer is still being published.
    let has_installer = release
        .assets
        .iter()
        .any(|asset| asset.name.ends_with("_x64-setup.exe"));
    Ok(EditionUpdate {
        version: format!("r{latest}"),
        available: latest > current && has_installer,
        url: format!("https://github.com/{REPO}/releases/tag/r{latest}"),
    })
}

#[tauri::command]
pub async fn check_software_update() -> Result<EditionUpdate, String> {
    let offline = |error: String| format!("检查更新失败：连不上 GitHub，请稍后再试（{error}）");
    let mut response = crate::downloads::client()?
        .get(format!(
            "https://api.github.com/repos/{REPO}/releases/latest"
        ))
        .header("Accept", "application/vnd.github+json")
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .map_err(|error| offline(error.to_string()))?;
    let status = response.status().as_u16();
    if matches!(status, 403 | 429) {
        return Err("检查更新失败：GitHub 暂时限制了查询次数，请一小时后再试".into());
    }
    if status != 200 {
        return Err(offline(format!("HTTP {status}")));
    }
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| offline(error.to_string()))?
    {
        if body.len() + chunk.len() > MAX_RESPONSE {
            return Err("检查更新失败：看不懂 GitHub 返回的发布信息".into());
        }
        body.extend_from_slice(&chunk);
    }
    evaluate(&body, current_revision())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, asset: &str) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({
            "tag_name": tag, "html_url": "https://example.com/elsewhere",
            "assets": [{ "name": asset, "size": 1 }],
        }))
        .unwrap()
    }
    const SETUP: &str = "D2RHub_1.0.9_zh-TW-r27_x64-setup.exe";

    #[test]
    fn this_build_knows_its_own_revision() {
        assert!(current_revision().unwrap() >= 26);
    }

    #[test]
    fn only_a_higher_revision_is_announced() {
        let available = |tag: &str, current| {
            evaluate(&release(tag, SETUP), Some(current))
                .unwrap()
                .available
        };
        assert!(available("r27", 26));
        assert!(available("r100", 99));
        assert!(!available("r26", 26));
        assert!(!available("r9", 26));
    }

    #[test]
    fn the_page_is_always_this_repository_whatever_the_response_says() {
        assert_eq!(
            evaluate(&release("r27", SETUP), Some(26)).unwrap(),
            EditionUpdate {
                version: "r27".into(),
                available: true,
                url: "https://github.com/jasonyi0405/D2RHub-zh-TW/releases/tag/r27".into(),
            }
        );
    }

    #[test]
    fn a_release_waits_for_its_installer_and_foreign_tags_are_errors() {
        assert!(
            !evaluate(&release("r27", "notes.txt"), Some(26))
                .unwrap()
                .available
        );
        for tag in ["v1.0.10", "r", "r+27", "r27-beta", "27", "r99999999999"] {
            assert!(evaluate(&release(tag, SETUP), Some(26)).is_err(), "{tag}");
        }
        assert!(evaluate(b"<html>", Some(26)).is_err());
    }

    #[test]
    #[ignore = "Uses the public GitHub release of this edition"]
    fn live_latest_release_is_readable() {
        let update = tauri::async_runtime::block_on(check_software_update()).unwrap();
        println!("{update:?} current={:?}", current_revision());
        assert!(revision_number(&update.version).unwrap() >= 25);
    }
}
