//! Where updates of this edition come from: the GitHub releases of its own repository.
//! The author's release index is not consulted, because installing the author's build
//! would replace this one.
use crate::downloads::{Mirror, Payload};
use serde::Deserialize;
use std::time::Duration;

const REPO: &str = "jasonyi0405/D2RHub-zh-TW";
const BUILD_INFO: &str = include_str!("../../src/localization/buildInfo.json");
const MAX_RESPONSE: usize = 1024 * 1024;

#[derive(Clone, Debug)]
pub(crate) struct Latest {
    pub revision: u32,
    /// The release page, with the notes and a manual download.
    pub page: String,
    /// Absent while the release is still being published.
    pub installer: Option<Payload>,
}

impl Latest {
    pub fn name(&self) -> String {
        format!("r{}", self.revision)
    }

    pub fn is_newer(&self) -> bool {
        self.is_newer_than(current_revision())
    }

    fn is_newer_than(&self, current: Option<u32>) -> bool {
        self.installer.is_some() && current.is_some_and(|current| self.revision > current)
    }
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
    size: u64,
    /// `sha256:<hex>`, computed by GitHub when the file was uploaded.
    digest: Option<String>,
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

/// The address is built here from checked parts; the one in the response is not used.
fn installer(revision: u32, asset: &Asset) -> Option<Payload> {
    let version = asset
        .name
        .strip_prefix("D2RHub_")?
        .strip_suffix(&format!("_zh-TW-r{revision}_x64-setup.exe"))?;
    semver::Version::parse(version)
        .ok()
        .filter(|version| version.pre.is_empty() && version.build.is_empty())?;
    let sha256 = asset.digest.as_deref()?.strip_prefix("sha256:")?;
    if sha256.len() != 64
        || !sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
        || asset.size == 0
        || asset.size > 1024 * 1024 * 1024
    {
        return None;
    }
    Some(Payload {
        version: version.to_string(),
        size: asset.size,
        sha256: sha256.to_ascii_lowercase(),
        mirrors: vec![Mirror {
            platform: "github".into(),
            url: format!(
                "https://github.com/{REPO}/releases/download/r{revision}/{}",
                asset.name
            ),
        }],
    })
}

fn read_release(body: &[u8]) -> Result<Latest, String> {
    let unreadable = || "检查更新失败：看不懂 GitHub 返回的发布信息".to_string();
    let release: Release = serde_json::from_slice(body).map_err(|_| unreadable())?;
    let revision = revision_number(&release.tag_name).ok_or_else(unreadable)?;
    Ok(Latest {
        revision,
        page: format!("https://github.com/{REPO}/releases/tag/r{revision}"),
        installer: release
            .assets
            .iter()
            .find_map(|asset| installer(revision, asset)),
    })
}

pub(crate) async fn latest() -> Result<Latest, String> {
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
    read_release(&body)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIGEST: &str = "sha256:F5E35598F90ED63D625365D00DC362D555B5838459CE1498A927EB9CAA3C31F7";

    fn release(tag: &str, asset: serde_json::Value) -> Result<Latest, String> {
        read_release(
            &serde_json::to_vec(&serde_json::json!({
                "tag_name": tag, "html_url": "https://example.com/elsewhere",
                "assets": [{ "name": "notes.txt", "size": 1, "digest": null }, asset],
            }))
            .unwrap(),
        )
    }
    fn setup(revision: &str) -> serde_json::Value {
        serde_json::json!({
            "name": format!("D2RHub_1.0.9_zh-TW-{revision}_x64-setup.exe"),
            "size": 17954629, "digest": DIGEST,
            "browser_download_url": "https://example.com/elsewhere.exe",
        })
    }

    #[test]
    fn this_build_knows_its_own_revision() {
        assert!(current_revision().unwrap() >= 26);
    }

    #[test]
    fn only_a_higher_revision_is_an_update() {
        let newer = |tag: &str, current| {
            release(tag, setup(tag))
                .unwrap()
                .is_newer_than(Some(current))
        };
        assert!(newer("r27", 26));
        assert!(newer("r100", 99));
        assert!(!newer("r26", 26));
        assert!(!newer("r9", 26));
        assert!(!release("r27", setup("r27")).unwrap().is_newer_than(None));
    }

    #[test]
    fn page_and_installer_are_always_this_repository_whatever_the_response_says() {
        let latest = release("r27", setup("r27")).unwrap();
        assert_eq!(latest.name(), "r27");
        assert_eq!(
            latest.page,
            "https://github.com/jasonyi0405/D2RHub-zh-TW/releases/tag/r27"
        );
        let installer = latest.installer.unwrap();
        assert_eq!(installer.version, "1.0.9");
        assert_eq!(installer.size, 17954629);
        assert_eq!(installer.sha256, DIGEST[7..].to_lowercase());
        assert_eq!(installer.mirrors.len(), 1);
        assert_eq!(installer.mirrors[0].url, "https://github.com/jasonyi0405/D2RHub-zh-TW/releases/download/r27/D2RHub_1.0.9_zh-TW-r27_x64-setup.exe");
    }

    #[test]
    fn a_release_without_a_matching_checked_installer_is_not_an_update() {
        let with = |key: &str, value: serde_json::Value| {
            let mut asset = setup("r27");
            asset[key] = value;
            release("r27", asset).unwrap()
        };
        let named = |name: &str| with("name", name.into());
        for latest in [
            named("D2RHub_1.0.9_zh-TW-r26_x64-setup.exe"),
            named("D2RHub_1.0.9_x64-setup.exe"),
            named("D2RHub_../../x_zh-TW-r27_x64-setup.exe"),
            named("D2RHub_1.0.9-beta.1_zh-TW-r27_x64-setup.exe"),
            with("digest", serde_json::Value::Null),
            with("digest", "sha256:1234".into()),
            with("digest", "md5:1234".into()),
            with("size", 0.into()),
        ] {
            assert!(latest.installer.is_none(), "{latest:?}");
            assert!(!latest.is_newer_than(Some(26)));
        }
    }

    #[test]
    fn foreign_tags_and_unreadable_answers_are_errors() {
        for tag in ["v1.0.10", "r", "r+27", "r27-beta", "27", "r99999999999"] {
            assert!(release(tag, setup(tag)).is_err(), "{tag}");
        }
        assert!(read_release(b"<html>").is_err());
    }
}
