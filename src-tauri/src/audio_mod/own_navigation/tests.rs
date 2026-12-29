use super::*;
use std::fs;

struct Sample(PathBuf);

impl Sample {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!("own-nav-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        Self(root)
    }

    fn data(&self) -> PathBuf {
        self.0.join("app")
    }

    /// An export: the outer folder, `D2RNav` and `D2RNav.mpq` in it.
    fn export(&self, name: &str, overlay: bool) -> PathBuf {
        let folder = self.0.join(name);
        let mpq = folder.join("D2RNav").join(PACKAGE);
        let mut files = vec!["modinfo.json".to_string()];
        files.extend(
            super::super::nav_resource::SHADERS.map(|name| format!("data/hd/shaders/{name}")),
        );
        files.push("data/hd/env/preset/act1/town/towne1.json".into());
        if overlay {
            files.push(OVERLAY.into());
            files.extend(OVERLAY_PARTS.map(str::to_string));
        }
        for rel in files {
            write(&mpq, &rel, rel.as_bytes());
        }
        folder
    }

    fn tree(folder: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut files = Vec::new();
        let mut todo = vec![folder.to_path_buf()];
        while let Some(directory) = todo.pop() {
            for entry in fs::read_dir(directory).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    todo.push(path);
                } else {
                    files.push((path.clone(), fs::read(path).unwrap()));
                }
            }
        }
        files.sort();
        files
    }
}

impl Drop for Sample {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn write(root: &Path, rel: &str, bytes: &[u8]) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

#[test]
fn all_three_ways_to_choose_an_export_lead_to_the_same_copy() {
    let sample = Sample::new();
    let folder = sample.export("export", true);
    // The builder itself may lie next to the export.
    fs::write(folder.join("D2RNavBuilder.exe"), b"MZ").unwrap();
    let before = Sample::tree(&folder);
    let mut versions = Vec::new();
    for chosen in [
        folder.clone(),
        folder.join("D2RNav"),
        folder.join("D2RNav").join(PACKAGE),
    ] {
        let staged = stage(&chosen).unwrap();
        versions.push(staged.version().to_string());
        assert_eq!(staged.folder, chosen);
        let (stage, package) = staged.into_package(NavMode::Full).unwrap();
        assert!(package.starts_with(stage.path()));
        assert!(package.ends_with(format!("v{}/Full", versions[0])));
        for (path, bytes) in Sample::tree(&folder.join("D2RNav")) {
            let rel = path.strip_prefix(folder.join("D2RNav").join(PACKAGE));
            assert_eq!(fs::read(package.join(rel.unwrap())).unwrap(), bytes);
        }
    }
    assert_eq!(versions[0], versions[1]);
    assert_eq!(versions[0], versions[2]);
    assert!(is_own(&versions[0]));
    assert_eq!(versions[0].len(), "custom-".len() + 12);
    assert_eq!(Sample::tree(&folder), before);
}

#[test]
fn an_export_without_the_overlay_is_for_the_minimap() {
    let sample = Sample::new();
    let plain = sample.export("plain", false);
    for mode in [NavMode::Full, NavMode::Head, NavMode::Feet] {
        let error = stage(&plain).unwrap().into_package(mode).err().unwrap();
        assert!(error.contains("只能使用小地图模式"), "{error}");
    }
    for mode in [NavMode::Map, NavMode::MapWalk] {
        let (_stage, package) = stage(&plain).unwrap().into_package(mode).unwrap();
        assert!(package.ends_with(format!("{mode:?}")));
    }
    let overlay = sample.export("overlay", true);
    for mode in [NavMode::Full, NavMode::Head, NavMode::Feet] {
        stage(&overlay).unwrap().fits(mode).unwrap();
    }
    for mode in [NavMode::Map, NavMode::MapWalk] {
        let error = stage(&overlay).unwrap().fits(mode).unwrap_err();
        assert!(error.contains("不能使用小地图模式"), "{error}");
    }
}

#[test]
fn incomplete_or_foreign_folders_are_refused_with_the_reason() {
    let sample = Sample::new();
    let mpq = |folder: &Path| folder.join("D2RNav").join(PACKAGE);
    let refuse = |name: &str, change: &dyn Fn(&Path), expected: &str| {
        let folder = sample.export(name, true);
        change(&mpq(&folder));
        let before = Sample::tree(&folder);
        let error = stage(&folder).err().unwrap();
        assert!(error.contains(expected), "{name}: {error}");
        assert_eq!(
            describe(&sample.data(), Some(folder.to_string_lossy().into()), None).problem,
            Some(error)
        );
        assert_eq!(Sample::tree(&folder), before, "{name}");
    };
    for name in super::super::nav_resource::SHADERS {
        let path = format!("data/hd/shaders/{name}");
        refuse(
            &format!("no-{name}"),
            &|root| fs::remove_file(root.join(&path)).unwrap(),
            &format!("缺少着色器 {name}"),
        );
        refuse(
            &format!("empty-{name}"),
            &|root| write(root, &path, b""),
            &format!("缺少着色器 {name}"),
        );
    }
    for rel in OVERLAY_PARTS {
        refuse(
            &format!("no-{}", rel.replace('/', "-")),
            &|root| fs::remove_file(root.join(rel)).unwrap(),
            "缺少叠加层文件",
        );
    }
    for rel in [
        "run.exe",
        "data/run.exe",
        "data/global/noextension",
        "readme.txt",
        "data/hd/x.json.dll",
    ] {
        refuse(
            &rel.replace('/', "-"),
            &|root| write(root, rel, b"x"),
            &format!("不支持的文件 {rel}"),
        );
    }
    refuse(
        "too-many",
        &|root| {
            for index in 0..MAX_FILES {
                write(root, &format!("data/many/{index}.json"), b"{}");
            }
        },
        "太多或太大",
    );
    let empty = sample.0.join("empty");
    fs::create_dir_all(&empty).unwrap();
    assert!(stage(&empty).err().unwrap().contains("没有 D2RNav.mpq"));
    // A packed file is not an export of the builder.
    fs::write(empty.join(PACKAGE), b"MPQ").unwrap();
    assert!(stage(&empty).err().unwrap().contains("没有 D2RNav.mpq"));
    let gone = sample.0.join("gone");
    let error = stage(&gone).err().unwrap();
    assert!(error.contains("找不到 D2RNav 文件夹") && error.contains("gone"));
}

#[cfg(windows)]
#[test]
fn links_are_never_followed() {
    let sample = Sample::new();
    let folder = sample.export("linked", true);
    let elsewhere = sample.0.join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    let mpq = folder.join("D2RNav").join(PACKAGE);
    // The command reads a forward slash as an option.
    let link = mpq.join("data").join("global").join("linked");
    fs::create_dir_all(link.parent().unwrap()).unwrap();
    // Junctions need no special rights, unlike symbolic links.
    let junction = |link: &Path, target: &Path| {
        let made = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(link)
            .arg(target)
            .output()
            .unwrap();
        assert!(made.status.success());
    };
    junction(&link, &elsewhere);
    let error = stage(&folder).err().unwrap();
    assert!(error.contains("含有链接 data/global/linked"), "{error}");
    fs::remove_dir(&link).unwrap();
    stage(&folder).unwrap();
    let outer = sample.0.join("outer");
    fs::create_dir_all(&outer).unwrap();
    junction(&outer.join("D2RNav"), &folder.join("D2RNav"));
    assert!(stage(&outer).err().unwrap().contains("含有链接"));
    fs::remove_dir(outer.join("D2RNav")).unwrap();
}

#[test]
fn the_label_follows_the_content_and_is_never_older_or_newer() {
    let sample = Sample::new();
    let folder = sample.export("export", true);
    let version = |folder: &Path| stage(folder).unwrap().version().to_string();
    let first = version(&folder);
    // The name of the export does not matter, what it holds does.
    assert_eq!(first, version(&sample.export("other", true)));
    let mpq = folder.join("D2RNav").join(PACKAGE);
    write(&mpq, "modinfo.json", br#"{"name":"Mine"}"#);
    assert_eq!(first, version(&folder));
    write(&mpq, "data/hd/shaders/ps_ui_p.bin", b"another colour");
    let second = version(&folder);
    assert_ne!(first, second);
    let group = |version: &str| super::super::GeneratorFeatureGroup {
        id: "d2rnav_full".into(),
        recipe_version: 1,
        fingerprint: format!("{version}-zhCN-Full"),
        reused_from_source: false,
    };
    let groups = [group(&first)];
    crate::domain::mod_processing::validate_feature_group_entries(&groups, 7).unwrap();
    assert_eq!(nav_catalog::installed(&groups), Some(first.clone()));
    assert!(!nav_catalog::outdated(&groups) && !nav_catalog::downgrades(&groups));
    assert!(!crate::downloads::version_newer(
        &nav_catalog::latest(),
        &first
    ));
    let record = json!({"feature_groups": groups});
    assert_eq!(of_record(&record), Some(first));
    assert_eq!(
        of_record(&json!({"feature_groups": [group("4.3.1")]})),
        None
    );
}

#[test]
fn folders_are_remembered_and_a_missing_one_is_explained() {
    let sample = Sample::new();
    let data = sample.data();
    fs::create_dir_all(&data).unwrap();
    let nothing = describe(&data, None, None);
    assert!(nothing.folder.is_none() && nothing.problem.is_none());
    let folder = sample.export("export", false);
    let text = folder.to_string_lossy().into_owned();
    let found = describe(&data, Some(text.clone()), None);
    assert_eq!(
        (found.overlay, found.files, found.problem),
        (false, 7, None)
    );
    let version = found.version.unwrap();
    // The last folder comes back by itself, that of a Mod only once it was used.
    assert_eq!(describe(&data, None, None).folder, Some(text.clone()));
    let unknown = describe(&data, None, Some(version.clone()));
    assert!(unknown.problem.unwrap().contains("请重新选择"));
    assert!(stage_again(&data, &version).is_err());
    remember(&data, &folder, Some(&version));
    let known = describe(&data, None, Some(version.clone()));
    assert_eq!(known.folder, Some(text.clone()));
    assert_eq!(known.version, Some(version.clone()));
    assert!(!stage_again(&data, &version).unwrap().1);
    // A folder that could not be used does not replace the last one.
    let _ = describe(
        &data,
        Some(sample.0.join("gone").to_string_lossy().into()),
        None,
    );
    assert_eq!(describe(&data, None, None).folder, Some(text));
    let mpq = folder.join("D2RNav").join(PACKAGE);
    write(&mpq, "data/global/excel/states.txt", b"new");
    let (staged, changed) = stage_again(&data, &version).unwrap();
    assert!(changed && staged.version() != version);
    fs::remove_dir_all(&folder).unwrap();
    let error = stage_again(&data, &version).err().unwrap();
    assert!(error.contains("找不到 D2RNav 文件夹"), "{error}");
    assert_eq!(describe(&data, None, Some(version)).problem, Some(error));
}

#[test]
fn sources_are_read_from_what_the_interface_sends() {
    assert_eq!(Source::parse(None).unwrap(), Source::Keep);
    assert_eq!(Source::parse(Some("official")).unwrap(), Source::Official);
    assert_eq!(
        Source::parse(Some(r"D:\D2RNav")).unwrap(),
        Source::Folder(r"D:\D2RNav".into())
    );
    for invalid in ["", "D2RNav", "Official"] {
        assert!(Source::parse(Some(invalid)).is_err(), "{invalid}");
    }
}

#[test]
fn the_same_mode_is_only_kept_for_the_same_navigation() {
    use super::super::nav_resource::{needed, replaced_by};
    let sample = Sample::new();
    let folder = sample.export("export", true);
    let own = || Package::Own(stage(&folder).unwrap());
    let label = stage(&folder).unwrap().version().to_string();
    let source = sample.0.join("Processed");
    let install = |version: &str| {
        let record = json!({"feature_groups": [{
            "id": "d2rnav_full", "recipe_version": 1, "fingerprint": format!("{version}-zhCN-Full")
        }]});
        write(
            &source,
            "d2rhub-mod-manifest.json",
            record.to_string().as_bytes(),
        );
    };
    let latest = nav_catalog::latest();
    let check = |package: &Package| needed(Some(&source), NavMode::Full, false, package);
    for (installed, package, kept) in [
        (latest.as_str(), Package::Keep, true),
        (latest.as_str(), Package::Official, true),
        (latest.as_str(), own(), false),
        (label.as_str(), Package::Keep, true),
        (label.as_str(), Package::Official, false),
        (label.as_str(), own(), true),
        ("custom-000000000000", own(), false),
    ] {
        install(installed);
        assert_eq!(replaced_by(&package, installed), !kept, "{installed}");
        match check(&package) {
            Ok(needs) => assert!(kept && !needs, "{installed}"),
            Err(error) => assert!(
                !kept && error.contains("需要使用原始 Mod 重做"),
                "{installed}: {error}"
            ),
        }
    }
    // The content changed since: the same folder is not the same navigation.
    install(&label);
    let shader = folder
        .join("D2RNav")
        .join(PACKAGE)
        .join("data/hd/shaders/vs_ui_v.bin");
    fs::write(shader, b"edited").unwrap();
    assert!(check(&own()).is_err());
    // Mods with shaders of their own are refused for both sources.
    let plain = sample.0.join("Shaders");
    write(&plain, "Shaders.mpq/data/hd/shaders/ps_ui_p.bin", b"mine");
    for package in [Package::Keep, Package::Official, own()] {
        let error = needed(Some(&plain), NavMode::Full, false, &package).unwrap_err();
        assert!(error.contains("自带修改过的着色器"), "{error}");
        assert!(needed(None, NavMode::Full, false, &package).unwrap());
    }
}
