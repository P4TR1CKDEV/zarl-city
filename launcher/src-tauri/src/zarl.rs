//! ZARL utilities: inspect caches without touching valid translations or PSOs.
use std::{fs, path::Path, time::{Duration, SystemTime}};
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use tauri::{State, async_runtime};
use crate::{Config, Launcher, Reply, begin_operation, reply};

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheSize {
    name: String,
    bytes: u64,
    files: u64,
    stale_temporary_bytes: u64,
}

fn linked(meta: &fs::Metadata) -> bool {
    #[cfg(windows)] {
        use std::os::windows::fs::MetadataExt;
        meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))] { meta.file_type().is_symlink() }
}

fn walk(dir: &Path, size: &mut CacheSize, cleanup: bool) -> Result<()> {
    let meta = match fs::symlink_metadata(dir) {
        Ok(meta) => meta,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e).with_context(|| format!("Inspecting {}", dir.display())),
    };
    ensure!(!linked(&meta), "Cache inspection does not follow links: {}", dir.display());
    ensure!(meta.is_dir(), "Expected a cache directory: {}", dir.display());
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        let meta = fs::symlink_metadata(&path)?;
        ensure!(!linked(&meta), "Cache inspection does not follow links: {}", path.display());
        if meta.is_dir() { walk(&path, size, cleanup)?; }
        else if meta.is_file() {
            size.bytes += meta.len();
            size.files += 1;
            // Only abandoned temporary writes; never any final cache entry.
            let stale = path.extension().is_some_and(|e| e == "tmp")
                && meta.modified().ok().and_then(|t| SystemTime::now().duration_since(t).ok())
                    .is_some_and(|age| age >= Duration::from_secs(7 * 86400));
            if stale {
                size.stale_temporary_bytes += meta.len();
                if cleanup { fs::remove_file(&path)?; }
            }
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn zarl_cache(state: State<'_, Launcher>, cleanup: bool) -> Reply<Vec<CacheSize>> {
    let state = state.inner().clone();
    async_runtime::spawn_blocking(move || {
        let (_op, _settings) = begin_operation(&state, "Another operation is in progress")?;
        reply((|| {
            ensure!(!state.runner.busy(), "Stop the game or shader preparation before inspecting caches");
            let config = Config::load(&state.base)?;
            let root = crate::config::writable_dir(&config.paths.cache_dir)?;
            let mut sizes = Vec::new();
            for name in ["shaders", "pipelines/blobs", "dstorage"] {
                let mut size = CacheSize { name: name.into(), ..Default::default() };
                walk(&root.join(name), &mut size, cleanup)?;
                sizes.push(size);
            }
            Ok(sizes)
        })())
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn zarl_unclean(state: State<'_, Launcher>) -> bool {
    state.base.join("zarl-unclean-play").is_file() && !state.runner.busy()
}

#[tauri::command]
pub async fn zarl_drs(state: State<'_, Launcher>) -> Reply<String> {
    let state = state.inner().clone();
    async_runtime::spawn_blocking(move || reply((|| {
        let config = Config::load(&state.base)?;
        let exe = &config.paths.larp_exe;
        ensure!(exe.file_name().is_some_and(|n| n.eq_ignore_ascii_case("zarl.exe")),
            "Select zarl.exe to preserve the NVIDIA application mapping");
        crate::config::validate_runner_target(exe)?;
        let mut child = crate::platform::command(exe).arg("nvprofile-check")
            .stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn()?;
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        loop {
            if child.try_wait()?.is_some() { break; }
            if std::time::Instant::now() >= deadline {
                let _ = child.kill(); let _ = child.wait();
                anyhow::bail!("NVIDIA profile verification timed out");
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        let output = child.wait_with_output()?;
        ensure!(matches!(output.status.code(), Some(0 | 3 | 4)), "Engine does not support DRS verification");
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    })())).await.map_err(|e| e.to_string())?
}

#[test]
fn inspector_counts_nested_files_and_keeps_final_entries() {
    let tmp = tempfile::tempdir().unwrap();
    fs::create_dir(tmp.path().join("nested")).unwrap();
    fs::write(tmp.path().join("nested/valid.blob"), b"1234").unwrap();
    fs::write(tmp.path().join("recent.tmp"), b"12").unwrap();
    let mut size = CacheSize::default();
    walk(tmp.path(), &mut size, true).unwrap();
    assert_eq!((size.bytes, size.files, size.stale_temporary_bytes), (6, 2, 0));
    assert!(tmp.path().join("nested/valid.blob").is_file());
    assert!(tmp.path().join("recent.tmp").is_file());
}
