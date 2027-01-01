use std::path::PathBuf;

use neorf_core::foundation::options::{NeoRFLaunchOptions, NeoRFLoaderKind};
use neorf_core::launcher::{NeoRFLaunch, NeoRFPrepared};
use neorf_core::resolver::{NeoRFGameFiles, NeoRFResolvedVersion};

fn prepared(id: &str) -> NeoRFPrepared {
    let json = serde_json::from_value(serde_json::json!({
        "id": id,
        "mainClass": "net.minecraft.client.main.Main",
        "downloads": {}
    }))
    .unwrap();
    NeoRFPrepared {
        version: NeoRFResolvedVersion {
            id: id.to_owned(),
            json,
            raw: "{}".to_owned(),
        },
        loader: None,
        loader_build: None,
        java: PathBuf::from("java"),
        natives_list: false,
        files: NeoRFGameFiles::default(),
    }
}

fn temp_root(label: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "neorf-core-install-record-{label}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    root
}

fn record(root: &std::path::Path, id: &str) -> serde_json::Value {
    let path = NeoRFLaunch::installed_marker(root, id);
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn launch(
    root: &std::path::Path,
    enabled: bool,
    kind: Option<NeoRFLoaderKind>,
    build: &str,
) -> NeoRFLaunch {
    let mut options = NeoRFLaunchOptions::new(root, "1.21.8");
    options.loader.enable = enabled;
    options.loader.kind = kind;
    options.loader.build = build.to_owned();
    NeoRFLaunch::without_account(options).unwrap()
}

#[test]
fn disabled_loader_records_a_vanilla_installation_even_if_a_draft_kind_was_left() {
    let root = temp_root("vanilla");
    // This models a download draft where the user last browsed Fabric, then
    // chose vanilla. A previous global-enable flag must not leak into the
    // installed record.
    let launch = launch(&root, false, Some(NeoRFLoaderKind::Fabric), "0.20.1");
    let item = prepared("1.21.8");
    launch.mark_installed(&item).unwrap();
    let json = record(&root, "1.21.8");
    assert_eq!(json["version"], "1.21.8");
    assert_eq!(json["schemaVersion"], 3);
    assert!(json["loaderKind"].is_null());
    assert_eq!(json["loaderBuild"], "latest");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn enabled_loader_records_the_exact_installed_kind_and_build() {
    let root = temp_root("fabric");
    let launch = launch(&root, true, Some(NeoRFLoaderKind::Fabric), "0.16.9");
    launch.mark_installed(&prepared("1.21.8")).unwrap();
    let json = record(&root, "1.21.8");
    assert_eq!(json["version"], "1.21.8");
    assert_eq!(json["loaderKind"], "fabric");
    assert_eq!(json["loaderBuild"], "0.16.9");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn loader_record_stores_the_resolved_build_instead_of_latest() {
    let root = temp_root("resolved");
    let launch = launch(&root, true, Some(NeoRFLoaderKind::Fabric), "latest");
    let mut item = prepared("1.21.8");
    item.loader_build = Some("0.19.3".to_owned());
    launch.mark_installed(&item).unwrap();
    let json = record(&root, "1.21.8");
    assert_eq!(json["schemaVersion"], 3);
    assert_eq!(json["loaderKind"], "fabric");
    assert_eq!(json["loaderBuild"], "0.19.3");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn reinstalling_as_vanilla_overwrites_the_old_loader_record() {
    let root = temp_root("overwrite");
    let item = prepared("1.21.8");
    launch(&root, true, Some(NeoRFLoaderKind::Fabric), "0.16.9")
        .mark_installed(&item)
        .unwrap();
    assert_eq!(record(&root, "1.21.8")["loaderKind"], "fabric");

    launch(&root, false, None, "latest")
        .mark_installed(&item)
        .unwrap();
    let json = record(&root, "1.21.8");
    assert!(json["loaderKind"].is_null());
    assert_eq!(json["loaderBuild"], "latest");
    let _ = std::fs::remove_dir_all(root);
}
