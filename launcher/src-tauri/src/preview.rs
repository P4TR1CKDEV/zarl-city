use std::{fs, path::Path};

#[cfg(windows)]
fn ram() -> u64 {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: initialized, correctly sized output buffer.
    if unsafe { GlobalMemoryStatusEx(&mut m) }.is_ok() {
        m.ullTotalPhys >> 20
    } else {
        0
    }
}
#[cfg(not(windows))]
fn ram() -> u64 {
    0
}

fn reports(path: &Path) -> Vec<String> {
    use std::io::Read;
    let mut paths = fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| e.path())
        .filter(|p| {
            p.extension().is_some_and(|s| s == "run")
                && p.file_stem()
                    .and_then(|s| s.to_str())
                    .is_some_and(|s| s.parse::<u64>().is_ok())
        })
        .collect::<Vec<_>>();
    paths.sort_unstable();
    paths
        .iter()
        .rev()
        .take(12)
        .filter_map(|p| {
            let mut s = String::new();
            fs::File::open(p)
                .ok()?
                .take(16385)
                .read_to_string(&mut s)
                .ok()?;
            (s.len() <= 16384).then_some(s)
        })
        .collect()
}
#[tauri::command]
pub async fn preview_sessions() -> Result<(u64, Vec<String>, Option<Session>), String> {
    tauri::async_runtime::spawn_blocking(|| {
        let runs = std::env::var_os("APPDATA")
            .map(|p| reports(&Path::new(&p).join("app.zarl.city/benchmarks")))
            .unwrap_or_default();
        (ram(), runs, latest())
    })
    .await
    .map_err(|e| e.to_string())
}
#[test]
fn only_complete_bounded_reports() {
    let d = tempfile::tempdir().unwrap();
    for name in ["123.run", "121.run", "124.tmp", "other.run"] {
        fs::write(d.path().join(name), name).unwrap();
    }
    fs::write(d.path().join("125.run"), vec![0; 16385]).unwrap();
    assert_eq!(reports(d.path()), ["123.run", "121.run"]);
}

// Numeric summaries only. Never persist original log lines, paths or user data.
#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct Session {
    started: u64,
    frames: u64,
    micros: u64,
    game_ram: Option<u64>,
    card: Option<u64>,
    hitches: u64,
    device_errors: u64,
    discards: bool,
}
impl Session {
    pub fn observe(&mut self, line: &str) {
        if let Some((_, rest)) = line.split_once("times between presents over ")
            && let Some((frames, rest)) = rest.split_once(" frames:")
            && let Some((_, duration)) = rest.split_once("total interval ")
            && let (Ok(n), Some(us)) = (
                frames.parse::<u64>(),
                duration
                    .split_whitespace()
                    .next()
                    .and_then(|v| v.parse::<u64>().ok()),
            )
            && n > 0
            && us > 0
        {
            self.frames = self.frames.saturating_add(n);
            self.micros = self.micros.saturating_add(us);
        }
        if line.contains("card memory summary") {
            for field in line.split_ascii_whitespace() {
                if let Some((key, raw)) = field.split_once('=')
                    && let Ok(v) = raw.parse::<u64>()
                {
                    match key {
                        "ram_mb" => self.game_ram = self.game_ram.max(Some(v)),
                        "card_mb" => self.card = self.card.max(Some(v)),
                        _ => {}
                    }
                }
            }
        }
        if line.contains("hitch:")
            && line
                .split_once("dt_ms=")
                .and_then(|(_, s)| s.split_whitespace().next()?.parse::<f64>().ok())
                .is_some_and(|ms| ms >= 250.)
        {
            self.hitches += 1;
        }
        self.discards |= line.contains("zarl: initialized a discarded shared texture");
        if line.contains("host gpu failure:") || line.contains("dxgi_error_device_removed") {
            self.device_errors += 1
        }
    }
    pub fn finish(mut self, started: u64, pid: u32) -> std::io::Result<()> {
        self.started = started;
        let dir = std::path::PathBuf::from(
            std::env::var_os("APPDATA").ok_or(std::io::ErrorKind::NotFound)?,
        )
        .join("app.zarl.city/sessions");
        fs::create_dir_all(&dir)?;
        let tmp = dir.join(format!("{started}-{pid}.tmp"));
        fs::write(&tmp, serde_json::to_vec(&self)?)?;
        fs::rename(tmp, dir.join(format!("{started}-{pid}.json")))
    }
}
fn latest() -> Option<Session> {
    let dir = std::path::PathBuf::from(std::env::var_os("APPDATA")?).join("app.zarl.city/sessions");
    let path = fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|d| d.file_type().is_ok_and(|t| t.is_file()))
        .map(|d| d.path())
        .filter(|p| p.extension().is_some_and(|v| v == "json"))
        .max()?;
    if path.metadata().ok()?.len() > 4096 {
        return None;
    }
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}
#[test]
fn numeric_summary_handles_rotated_windows() {
    let mut s = Session::default();
    for _ in 0..2 {
        s.observe("times between presents over 300 frames: total interval 5000000 us")
    }
    s.observe("card memory summary pc_ram_mb=666 ram_mb=512 card_mb=4321");
    s.observe("hitch: dt_ms=304.2");
    assert_eq!(
        (s.frames, s.micros, s.game_ram, s.card, s.hitches),
        (600, 10000000, Some(512), Some(4321), 1)
    );
}
