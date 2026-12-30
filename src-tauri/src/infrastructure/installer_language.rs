//! The language picked in the installer, for the first start of Hub.
//! `windows/installer-hooks.nsh` shows that choice and Tauri's NSIS template stores it.

/// `Software\<manufacturer>\<productName>`; the manufacturer comes from the bundle identifier.
const KEY: &str = r"Software\d2rhub\D2RHub";
const VALUE: &str = "Installer Language";

/// The installer preselects Traditional Chinese, and so does Hub when nothing is recorded:
/// a silent install, or an install made from another Windows account.
pub(crate) fn installer_language() -> &'static str {
    recorded(KEY)
        .as_deref()
        .and_then(ui_language)
        .unwrap_or("zh-TW")
}

fn recorded(key: &str) -> Option<String> {
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(key)
        .ok()?
        .get_value(VALUE)
        .ok()
}

/// NSIS stores the Windows language identifier as decimal text.
fn ui_language(id: &str) -> Option<&'static str> {
    match id.trim() {
        "1028" => Some("zh-TW"),
        "2052" => Some("zh-CN"),
        "1033" => Some("en-US"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_installer_language_has_its_interface_language() {
        assert_eq!(ui_language("1028"), Some("zh-TW"));
        assert_eq!(ui_language("2052"), Some("zh-CN"));
        assert_eq!(ui_language("1033"), Some("en-US"));
        assert_eq!(ui_language("1041"), None);
        assert_eq!(ui_language(""), None);

        let config: serde_json::Value =
            serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();
        assert_eq!(
            config["bundle"]["windows"]["nsis"]["languages"],
            serde_json::json!(["SimpChinese", "TradChinese", "English"])
        );
        let manufacturer = config["identifier"]
            .as_str()
            .unwrap()
            .split('.')
            .nth(1)
            .unwrap();
        let product = config["productName"].as_str().unwrap();
        assert_eq!(KEY, format!(r"Software\{manufacturer}\{product}"));
    }

    #[test]
    fn reads_what_the_installer_recorded() {
        let key = format!(
            r"Software\d2rhub\Tests\InstallerLanguage-{}",
            uuid::Uuid::new_v4()
        );
        assert_eq!(recorded(&key), None);
        let user = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
        let (test, _) = user.create_subkey(&key).unwrap();
        test.set_value(VALUE, &"1028").unwrap();
        let read = recorded(&key);
        user.delete_subkey_all(&key).unwrap();
        assert_eq!(read.as_deref().and_then(ui_language), Some("zh-TW"));
    }
}
