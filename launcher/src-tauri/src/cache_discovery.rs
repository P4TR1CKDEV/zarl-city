//! Find existing Windows caches without importing files or trusting a cache as complete.
//! The engine checks content keys and payloads, and D3D12 can reject old driver blobs.
use crate::config::{self, Config, Paths};
use std::{
    env, fs,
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

// A single launch can put both file types into a fresh cache. Compare the
// distribution of their hash buckets as a bounded estimate of coverage.
// Never walk every cached file, and do not switch for small differences.
fn coverage(root: &Path) -> usize {
    [("shaders", 62), ("pipelines/blobs", 30)]
        .iter()
        .map(|(sub, len)| {
            let mut shards = fs::read_dir(root.join(sub))
                .into_iter()
                .flatten()
                .take(512)
                .flatten()
                .filter(|d| hex(&d.file_name(), 2) && d.file_type().is_ok_and(|t| t.is_dir()))
                .map(|d| d.path())
                .collect::<Vec<_>>();
            // Even a small new cache can have all 256 prefixes. Sample the same
            // prefixes on each run and count filenames, without reading payloads.
            shards.sort_unstable();
            let sample: usize = shards
                .iter()
                .take(8)
                .map(|dir| {
                    fs::read_dir(dir)
                        .into_iter()
                        .flatten()
                        .take(256)
                        .flatten()
                        .filter(|f| {
                            hex(&f.file_name(), *len) && f.file_type().is_ok_and(|t| t.is_file())
                        })
                        .count()
                })
                .sum();
            shards.len() + sample
        })
        .sum()
}

fn choose(current: &Path, candidates: &[PathBuf]) -> Option<PathBuf> {
    let mut best_rank = score(current);
    let mut best_size = if best_rank == 0 { 0 } else { coverage(current) };
    let mut best = None;
    for path in candidates {
        if path == current || best.as_ref() == Some(path) {
            continue;
        }
        let rank = score(path);
        if rank == 0 || rank < best_rank {
            continue;
        }
        let size = coverage(path);
        if rank == best_rank && size <= best_size + 8 + best_size / 4 {
            continue;
        }
        if ["", "shaders", "pipelines", "pipelines/blobs"]
            .iter()
            .any(|sub| {
                let dir = path.join(sub);
                config::writable_dir(&dir).is_err()
                    || (dir.exists() && tempfile::tempfile_in(&dir).is_err())
            })
        {
            continue;
        }
        best_rank = rank;
        best_size = size;
        best = Some(path.clone());
    }
    best
}

fn legacy_locations(dir: &Path, roots: &mut Vec<PathBuf>) {
    if !local(dir) || !dir.is_dir() {
        return;
    }
    if let Ok(Some(old)) = Config::read_saved(dir) {
        roots.push(old.paths.cache_dir);
        if let Some(parent) = old.paths.larp_exe.parent() {
            roots.push(parent.join("cache"));
        }
    }
    roots.push(dir.join("cache"));
}

// Upgrade old eager configurations once. After the migration the normal
// launcher toggle remains authoritative, including a user's choice to turn it off.
pub fn configure(config: &mut Config, base: &Path) -> bool {
    let changed = discover(&mut config.paths, base);
    if !config.cache_startup_applied && detected(&config.paths.cache_dir).is_some() {
        config.cache_startup_applied = true;
        config.launch.lazy_pipelines = true;
        return true;
    }
    changed
}

fn discover(paths: &mut Paths, base: &Path) -> bool {
    let beside = env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_owned));
    let roaming = if base.ends_with("app.zarl.city") {
        base.parent().map(Path::to_owned)
    } else {
        env::var_os("APPDATA").map(PathBuf::from)
    };
    let old = roaming.map(|dir| dir.join("app.skuza.vodka"));
    let current = &paths.cache_dir;
    // A saved custom location or environment override always wins, even if empty.
    if env::var_os("LARP_CACHE_DIR").is_some_and(|v| !v.is_empty())
        || (!current.as_os_str().is_empty()
            && *current != base.join("cache")
            && !beside
                .iter()
                .chain(old.iter())
                .any(|dir| *current == dir.join("cache")))
    {
        return false;
    }
    let mut roots = Vec::new();
    if let Some(dir) = old {
        legacy_locations(&dir, &mut roots);
    }
    roots.push(base.join("cache"));
    if let Some(dir) = beside {
        roots.push(dir.join("cache"));
        if let Some(parent) = dir.parent() {
            for name in ["VODKA", "vodka-win64"] {
                legacy_locations(&parent.join(name), &mut roots);
            }
        }
    }
    if let Some(home) = env::var_os("USERPROFILE").map(PathBuf::from) {
        for sub in [
            "Documents/VODKA",
            "Documents/vodka-win64",
            "Downloads/VODKA",
            "Desktop/vodka-win64",
            "Desktop/VODKA",
            "Downloads/vodka-win64",
            "Documents/zarlcity/dist",
        ] {
            legacy_locations(&home.join(sub), &mut roots);
        }
    }
    if let Some(local) = env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        legacy_locations(&local.join("VODKA"), &mut roots);
    }
    let mut seen = std::collections::HashSet::new();
    roots.retain(|root| seen.insert(root.clone()));
    if let Some(root) = choose(current, &roots) {
        paths.cache_dir = root;
        return true;
    }
    false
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
    fn picks_both_over_partial_and_keeps_existing_cache() {
        let tmp = tempfile::tempdir().unwrap();
        let active = tmp.path().join("cache");
        let partial = tmp.path().join("partial");
        let both = tmp.path().join("both");
        fixture(&partial, false);
        fixture(&both, true);
        fixture(&both, false);
        assert_eq!(
            choose(&active, &[partial.clone(), both.clone()]),
            Some(both.clone())
        );
        assert_eq!(
            choose(&active, std::slice::from_ref(&partial)),
            Some(partial.clone())
        );
        fixture(&active, true);
        assert_eq!(choose(&active, std::slice::from_ref(&partial)), None);
        assert_eq!(
            choose(&active, std::slice::from_ref(&both)),
            Some(both.clone())
        );
        assert_eq!(choose(&both, std::slice::from_ref(&partial)), None);
        assert_eq!(score(&active), 1);
        assert_eq!(score(&partial), 1);
    }

    #[test]
    fn populated_cache_beats_a_fresh_cache_with_both_types() {
        let dir = tempfile::tempdir().unwrap();
        let fresh = dir.path().join("fresh");
        let old = dir.path().join("old");
        for root in [&fresh, &old] {
            fixture(root, true);
            fixture(root, false);
        }
        assert_eq!(choose(&fresh, std::slice::from_ref(&old)), None);
        for i in 0..16 {
            let path = old.join(format!("pipelines/blobs/{i:02x}"));
            fs::create_dir_all(&path).unwrap();
            fs::copy(
                old.join("pipelines/blobs/ab").join("e".repeat(30)),
                path.join("e".repeat(30)),
            )
            .unwrap();
        }
        assert_eq!(
            choose(&fresh, std::slice::from_ref(&old)),
            Some(old.clone())
        );
        assert_eq!(choose(&old, &[fresh]), None);
    }

    #[test]
    fn more_entries_win_even_when_bucket_counts_are_equal() {
        let tmp = tempfile::tempdir().unwrap();
        let new = tmp.path().join("new");
        let old = tmp.path().join("old");
        for root in [&new, &old] {
            fixture(root, false);
            fixture(root, true);
        }
        let dir = old.join("pipelines/blobs/ab");
        for i in 1..32 {
            fs::copy(dir.join("e".repeat(30)), dir.join(format!("{i:030x}"))).unwrap();
        }
        assert_eq!(choose(&new, std::slice::from_ref(&old)), Some(old));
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

    #[test]
    fn discovers_previous_config_and_respects_custom_selection() {
        if env::var_os("LARP_CACHE_DIR").is_some() {
            return;
        }
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().join("app.zarl.city");
        let legacy = tmp.path().join("app.skuza.vodka");
        fs::create_dir_all(&legacy).unwrap();
        fs::create_dir_all(&base).unwrap();
        let warm = tmp.path().join("custom warm");
        fixture(&warm, true);
        fixture(&warm, false);
        let mut old = Config::default();
        old.paths.cache_dir = warm.clone();
        old.save(&legacy).unwrap();
        let mut cfg = Config::default();
        cfg.paths.cache_dir = base.join("cache");
        fixture(&cfg.paths.cache_dir, true);
        cfg.save(&base).unwrap();
        let mut migrated = Config::load(&base).unwrap();
        assert_eq!(migrated.paths.cache_dir, warm);
        assert!(migrated.launch.lazy_pipelines);
        migrated.launch.lazy_pipelines = false;
        migrated.save(&base).unwrap();
        assert!(!Config::load(&base).unwrap().launch.lazy_pipelines);
        assert_eq!(
            Config::read_saved(&base).unwrap().unwrap().paths.cache_dir,
            warm
        );
        let custom = tmp.path().join("empty explicit");
        cfg.paths.cache_dir = custom.clone();
        cfg.save(&base).unwrap();
        assert_eq!(Config::load(&base).unwrap().paths.cache_dir, custom);
    }
}
