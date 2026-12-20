//! Recognize locally compiled data only inside the selected directory.
//! The engine checks content keys and payloads, and D3D12 can reject old driver blobs.
use crate::config::Config;
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

fn hex(name: &std::ffi::OsStr, len: usize) -> bool {
    name.to_str()
        .is_some_and(|s| s.len() == len && s.bytes().all(|c| c.is_ascii_hexdigit()))
}

// Inspect a bounded sample of the two-level hash layout. Never recurse through the library.
fn entry(dir: &Path, remaining: usize, tag: &[u8]) -> bool {
    let mut budget = 64;
    for shard in fs::read_dir(dir).into_iter().flatten().take(512).flatten() {
        if !hex(&shard.file_name(), 2) || !shard.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        for item in fs::read_dir(shard.path())
            .into_iter()
            .flatten()
            .take(32)
            .flatten()
        {
            if !hex(&item.file_name(), remaining) || !item.file_type().is_ok_and(|t| t.is_file()) {
                continue;
            }
            let mut buf = [0; 8];
            if let Ok(mut file) = fs::File::open(item.path())
                && file.metadata().is_ok_and(|m| m.len() > 40)
                && file.read_exact(&mut buf).is_ok()
                && buf.starts_with(tag)
            {
                return true;
            }
            budget -= 1;
            if budget == 0 {
                return false;
            }
        }
    }
    false
}

fn local(path: &Path) -> bool {
    path.is_absolute() && !path.as_os_str().as_encoded_bytes().starts_with(b"\\\\")
}

fn score(root: &Path) -> u8 {
    if !local(root) {
        return 0;
    }
    u8::from(entry(&root.join("shaders"), 62, b"VSH5"))
        + u8::from(entry(&root.join("pipelines/blobs"), 30, b"VICBLOB1"))
}

pub fn detected(root: &Path) -> Option<PathBuf> {
    (score(root) != 0).then(|| root.to_owned())
}

// Migrate once. Never probe the old installation or move/delete the user’s files.
// A later directory chosen explicitly through Settings stays in effect.
pub fn configure(config: &mut Config, base: &Path) -> bool {
    if config.local_shader_cache
        || !(base.ends_with("preview-080") || base.ends_with("app.zarl.city"))
    {
        return false;
    }
    config.paths.cache_dir = base.join("compiled-cache-v1");
    config.launch.prepare_mode = "full".into();
    config.launch.custom_env = config
        .launch
        .custom_env
        .lines()
        .filter(|line| {
            !line
                .split_once('=')
                .is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case("LARP_CACHE_DIR"))
        })
        .collect::<Vec<_>>()
        .join("\n");
    config.local_shader_cache = true;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(root: &Path, shader: bool) {
        let (sub, n, header) = if shader {
            ("shaders/ab", 62, "VSH5")
        } else {
            ("pipelines/blobs/ab", 30, "VICBLOB1")
        };
        let dir = root.join(sub);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("e".repeat(n)),
            format!("{header}{}", "x".repeat(60)),
        )
        .unwrap();
    }

    #[test]
    fn starts_empty_then_preserves_new_entries_and_manual_selection() {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().join("preview-080");
        let old = tmp.path().join("old");
        fixture(&old, true);
        fixture(&old, false);
        let mut c = Config::default();
        c.paths.cache_dir = old.clone();
        c.launch.custom_env = "LARP_CACHE_DIR=old\nLARP_LOG=info".into();
        c.launch.prepare_mode = "fast".into();
        assert!(configure(&mut c, &base));
        assert_eq!(c.paths.cache_dir, base.join("compiled-cache-v1"));
        assert_eq!(c.launch.custom_env, "LARP_LOG=info");
        assert_eq!(c.launch.prepare_mode, "full");
        assert_eq!(detected(&c.paths.cache_dir), None);
        assert_eq!(score(&old), 2);
        fixture(&c.paths.cache_dir, true);
        assert!(!configure(&mut c, &base));
        assert_eq!(score(&c.paths.cache_dir), 1);
        c.paths.cache_dir = tmp.path().join("chosen");
        assert!(!configure(&mut c, &base));
        assert_eq!(c.paths.cache_dir, tmp.path().join("chosen"));
    }
    #[test]
    fn ignores_empty_bad_and_temporary_files() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("shaders/ff");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("a".repeat(62)), b"VSH5").unwrap();
        fs::write(dir.join("b".repeat(62)), [0; 128]).unwrap();
        fs::write(dir.join(".tmp-1"), format!("VSH5{}", "x".repeat(64))).unwrap();
        assert_eq!(detected(tmp.path()), None);
    }
}
