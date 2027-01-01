use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeoRFInstanceDeleteResult {
    pub id: String,
    pub method: String,
    pub path: String,
}

#[derive(Debug, Deserialize)]
struct NeoRFInstanceMetadata {
    version: String,
}

fn neorf_safe_id(id: &str) -> bool {
    !id.trim().is_empty()
        && id != "."
        && id != ".."
        && !id.contains('/')
        && !id.contains('\\')
        && !id.contains('\0')
        && Path::new(id)
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
}

fn neorf_resolve_instance(root: &str, id: &str) -> Result<(PathBuf, String), String> {
    if root.trim().is_empty() {
        return Err("游戏目录为空".to_owned());
    }
    if !neorf_safe_id(id) {
        return Err("实例编号不安全".to_owned());
    }
    let root_path = PathBuf::from(root.trim());
    let instances = root_path.join("instances");
    let directory = instances.join(id);
    let metadata = directory.join(".neorf").join("instance.json");
    let raw = std::fs::read_to_string(&metadata).map_err(|_| "找不到这个实例的记录".to_owned())?;
    let parsed: NeoRFInstanceMetadata =
        serde_json::from_str(&raw).map_err(|_| "实例记录已损坏，无法安全删除".to_owned())?;
    let link = std::fs::symlink_metadata(&directory).map_err(|_| "实例目录不存在".to_owned())?;
    if link.file_type().is_symlink() {
        return Err("实例目录是符号链接，拒绝删除".to_owned());
    }
    let canonical_instances =
        std::fs::canonicalize(&instances).map_err(|_| "无法确认实例根目录".to_owned())?;
    let canonical_directory =
        std::fs::canonicalize(&directory).map_err(|_| "无法确认实例目录".to_owned())?;
    if canonical_directory.parent() != Some(canonical_instances.as_path()) {
        return Err("实例目录不在受管范围内，拒绝删除".to_owned());
    }
    Ok((directory, parsed.version))
}

fn neorf_usage(path: &Path) -> u64 {
    let Ok(metadata) = std::fs::symlink_metadata(path) else {
        return 0;
    };
    if metadata.file_type().is_symlink() {
        return 0;
    }
    if metadata.is_file() {
        return metadata.len();
    }
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| neorf_usage(&entry.path()))
        .sum()
}

pub fn neorf_instance_disk_usage(root: String, id: String) -> Result<u64, String> {
    let (directory, _) = neorf_resolve_instance(&root, &id)?;
    Ok(neorf_usage(&directory))
}

#[cfg(windows)]
fn neorf_move_to_recycle_bin(path: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const NEORF_SCRIPT: &str = "Add-Type -AssemblyName Microsoft.VisualBasic; [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteDirectory($env:NEORF_RECYCLE_PATH, [Microsoft.VisualBasic.FileIO.UIOption]::OnlyErrorDialogs, [Microsoft.VisualBasic.FileIO.RecycleOption]::SendToRecycleBin)";
    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", NEORF_SCRIPT])
        .env("NEORF_RECYCLE_PATH", path)
        .creation_flags(0x08000000)
        .output()
        .map_err(|error| format!("无法启动回收站操作：{error}"))?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr);
        return Err(format!("移入回收站失败：{}", detail.trim()));
    }
    if path.exists() {
        return Err("移入回收站未完成，文件仍然保留".to_owned());
    }
    Ok(())
}

#[cfg(not(windows))]
fn neorf_move_to_recycle_bin(_path: &Path) -> Result<(), String> {
    Err("当前系统不支持回收站删除，请选择永久删除".to_owned())
}

fn neorf_delete_permanently(root: &Path, directory: &Path, id: &str) -> Result<(), String> {
    let trash = root.join(".neorf").join("trash");
    std::fs::create_dir_all(&trash).map_err(|error| format!("无法创建待删除区：{error}"))?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let staged = trash.join(format!("{id}-{stamp}"));
    std::fs::rename(directory, &staged).map_err(|error| format!("无法锁定待删除实例：{error}"))?;
    match std::fs::remove_dir_all(&staged) {
        Ok(()) => Ok(()),
        Err(error) => {
            let restored = std::fs::rename(&staged, directory).is_ok();
            Err(if restored {
                format!("永久删除失败，实例已恢复：{error}")
            } else {
                format!("永久删除失败，文件保留在 {}：{error}", staged.display())
            })
        }
    }
}

pub fn neorf_delete_instance(
    root: String,
    id: String,
    permanent: bool,
) -> Result<NeoRFInstanceDeleteResult, String> {
    let (directory, version) = neorf_resolve_instance(&root, &id)?;
    let snapshot = super::launch::neorf_game_manager().snapshot();
    let status = snapshot.view();
    if (status.starting || status.running || status.stopping)
        && snapshot.instance_id.as_deref() == Some(id.as_str())
    {
        return Err("这个实例的游戏还在运行或正在启动，请先结束游戏".to_owned());
    }
    let lock_key = format!(
        "{}|{}|{}",
        root.trim().to_ascii_lowercase(),
        id.to_ascii_lowercase(),
        version.to_ascii_lowercase()
    );
    let _lock = crate::neorf::game_session::NeoRFInstanceLock::acquire(&lock_key)
        .map_err(|_| "这个实例正在运行或被其他操作占用".to_owned())?;
    let result = if permanent {
        neorf_delete_permanently(Path::new(root.trim()), &directory, &id)
    } else {
        neorf_move_to_recycle_bin(&directory)
    };
    result?;
    Ok(NeoRFInstanceDeleteResult {
        id,
        method: if permanent {
            "permanent"
        } else {
            "recycle_bin"
        }
        .to_owned(),
        path: directory.display().to_string(),
    })
}

#[flutter_rust_bridge::frb(ignore)]
pub fn neorf_instances_noop() {}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(label: &str) -> (PathBuf, String) {
        let root = std::env::temp_dir().join(format!(
            "neorf-instance-{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let id = "test-instance".to_owned();
        let dir = root.join("instances").join(&id);
        std::fs::create_dir_all(dir.join(".neorf")).unwrap();
        std::fs::create_dir_all(dir.join("saves").join("world")).unwrap();
        std::fs::write(dir.join("saves/world/level.dat"), b"world").unwrap();
        std::fs::write(
            dir.join(".neorf/instance.json"),
            r#"{"schemaVersion":1,"id":"test-instance","name":"test","version":"1.21.1"}"#,
        )
        .unwrap();
        std::fs::create_dir_all(root.join("libraries")).unwrap();
        std::fs::write(root.join("libraries/shared.jar"), b"shared").unwrap();
        (root, id)
    }

    #[test]
    fn permanent_delete_removes_only_the_selected_instance() {
        let (root, id) = fixture("permanent");
        let result = neorf_delete_instance(root.to_string_lossy().into_owned(), id, true).unwrap();
        assert_eq!(result.method, "permanent");
        assert!(!root.join("instances/test-instance").exists());
        assert!(root.join("libraries/shared.jar").is_file());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn invalid_or_unknown_instances_cannot_be_deleted() {
        let (root, id) = fixture("validation");
        assert!(
            neorf_delete_instance(
                root.to_string_lossy().into_owned(),
                "../outside".to_owned(),
                true
            )
            .is_err()
        );
        assert!(
            neorf_delete_instance(
                root.to_string_lossy().into_owned(),
                "missing".to_owned(),
                true
            )
            .is_err()
        );
        assert!(root.join("instances").join(&id).exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn instance_lock_blocks_delete_until_released() {
        let (root, id) = fixture("locked");
        let root_text = root.to_string_lossy().into_owned();
        let lock_key = format!(
            "{}|{}|{}",
            root_text.trim().to_ascii_lowercase(),
            id,
            "1.21.1"
        );
        let lock = crate::neorf::game_session::NeoRFInstanceLock::acquire(&lock_key).unwrap();
        let error = neorf_delete_instance(root_text.clone(), id.clone(), true).unwrap_err();
        assert!(error.contains("占用"));
        assert!(root.join("instances").join(&id).exists());
        drop(lock);
        neorf_delete_instance(root_text, id, true).unwrap();
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn exited_game_does_not_block_deleting_its_instance() {
        let (root, id) = fixture("exited");
        let root_text = root.to_string_lossy().into_owned();
        let lock_key = format!(
            "{}|{}|{}",
            root_text.trim().to_ascii_lowercase(),
            id,
            "1.21.1"
        );
        let manager = super::super::launch::neorf_game_manager();
        let session = manager.begin_start(&id, &lock_key).unwrap();
        let _ = manager.mark_running(session, 424242).unwrap();
        manager.mark_ready(session);
        manager.mark_exited(session, Some(0));
        let status = manager.snapshot().view();
        assert!(!status.running && !status.starting && !status.stopping);
        assert_eq!(manager.snapshot().pid, Some(424242));
        assert_eq!(manager.snapshot().instance_id.as_deref(), Some(id.as_str()));
        let result = neorf_delete_instance(root_text.clone(), id.clone(), true).unwrap();
        assert_eq!(result.method, "permanent");
        assert!(!root.join("instances").join(id).exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[cfg(windows)]
    #[test]
    fn recycle_bin_delete_moves_whole_instance_and_preserves_shared_files() {
        let (root, id) = fixture("recycle");
        let result = neorf_delete_instance(root.to_string_lossy().into_owned(), id, false).unwrap();
        assert_eq!(result.method, "recycle_bin");
        assert!(!root.join("instances/test-instance").exists());
        assert!(root.join("libraries/shared.jar").is_file());
        let _ = std::fs::remove_dir_all(root);
    }
}
