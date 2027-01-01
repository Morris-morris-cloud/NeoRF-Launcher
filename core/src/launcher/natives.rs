use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use zip::ZipArchive;

use super::NeoRFError;
use crate::foundation::cancel::NeoRFCancelToken;

pub async fn neorf_extract_natives(
    archives: &[PathBuf],
    target: &Path,
    cancel: &NeoRFCancelToken,
) -> Result<(), NeoRFError> {
    if archives.is_empty() {
        return Ok(());
    }
    let archives = archives.to_vec();
    let target = target.to_path_buf();
    let cancel = cancel.clone();
    tokio::task::spawn_blocking(move || {
        let result = (|| {
            if cancel.is_cancelled() {
                return Err(NeoRFError::Cancelled);
            }
            std::fs::create_dir_all(&target).map_err(|source| neorf_io_error(&target, source))?;
            for archive in &archives {
                neorf_extract_one(archive, &target, &cancel)?;
            }
            Ok(())
        })();
        if cancel.is_cancelled() {
            let _ = std::fs::remove_dir_all(&target);
            return Err(NeoRFError::Cancelled);
        }
        result
    })
    .await?
}

fn neorf_extract_one(
    archive_path: &Path,
    target: &Path,
    cancel: &NeoRFCancelToken,
) -> Result<(), NeoRFError> {
    let file = File::open(archive_path).map_err(|source| neorf_io_error(archive_path, source))?;
    let mut archive = ZipArchive::new(file).map_err(|source| NeoRFError::Zip {
        path: archive_path.display().to_string(),
        source,
    })?;
    for index in 0..archive.len() {
        if cancel.is_cancelled() {
            return Err(NeoRFError::Cancelled);
        }
        let mut entry = archive.by_index(index).map_err(|source| NeoRFError::Zip {
            path: archive_path.display().to_string(),
            source,
        })?;
        let Some(relative) = entry.enclosed_name() else {
            continue;
        };
        if relative.starts_with("META-INF") {
            continue;
        }
        let destination = target.join(&relative);
        if entry.is_dir() {
            std::fs::create_dir_all(&destination)
                .map_err(|source| neorf_io_error(&destination, source))?;
            continue;
        }
        if let Some(parent) = destination.parent() {
            std::fs::create_dir_all(parent).map_err(|source| neorf_io_error(parent, source))?;
        }
        let mut output =
            File::create(&destination).map_err(|source| neorf_io_error(&destination, source))?;
        let mut buffer = [0u8; 64 * 1024];
        loop {
            if cancel.is_cancelled() {
                drop(output);
                let _ = std::fs::remove_file(&destination);
                return Err(NeoRFError::Cancelled);
            }
            let read = entry
                .read(&mut buffer)
                .map_err(|source| neorf_io_error(&destination, source))?;
            if read == 0 {
                break;
            }
            output
                .write_all(&buffer[..read])
                .map_err(|source| neorf_io_error(&destination, source))?;
        }
    }
    Ok(())
}

fn neorf_io_error(path: &Path, source: io::Error) -> NeoRFError {
    NeoRFError::Io {
        path: path.display().to_string(),
        source,
    }
}
