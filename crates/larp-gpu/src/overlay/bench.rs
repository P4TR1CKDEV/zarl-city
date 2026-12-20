//! Manual, bounded rendered-frame windows. File I/O runs off the present thread.
use std::{
    sync::{
        Mutex,
        atomic::{AtomicU32, Ordering::Relaxed},
    },
    time::{Instant, SystemTime, UNIX_EPOCH},
};
pub(crate) static INITIALIZED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static REQUEST: AtomicU32 = AtomicU32::new(0);
static LEFT: AtomicU32 = AtomicU32::new(0);
static MARKS: AtomicU32 = AtomicU32::new(0);
static RESULT: AtomicU32 = AtomicU32::new(0);
static RUN: Mutex<Option<Run>> = Mutex::new(None);
pub fn command(marker: bool) {
    REQUEST.fetch_or(if marker { 2 } else { 1 }, Relaxed);
}
pub fn status() -> String {
    let left = LEFT.load(Relaxed);
    if left > 0 {
        return format!("REC {left}s  Marks {}", MARKS.load(Relaxed));
    }
    match RESULT.load(Relaxed) {
        1 => "Saving...".into(),
        2 => "Saved in launcher".into(),
        3 => "Save failed".into(),
        4 => "Start with Ctrl+F9".into(),
        _ => "Ctrl+F9 to record".into(),
    }
}
struct Run {
    last: Instant,
    first: Instant,
    frames: Vec<f32>,
    marks: Vec<String>,
    ram: u64,
    vram: u64,
    pressure: u32,
    next: u64,
}
fn snapshot() -> String {
    let (ram, _) = super::perf::physical_memory().unwrap_or_default();
    let vram = crate::cardmem::figures().map_or(0, |f| f.used);
    format!(
        "{},{},{}",
        ram >> 20,
        vram >> 20,
        crate::cardmem::pressure_level()
    )
}
pub(super) fn frame(now: Instant) {
    let cmd = REQUEST.swap(0, Relaxed);
    if cmd == 0 && LEFT.load(Relaxed) == 0 {
        return;
    }
    let mut slot = RUN.lock().unwrap_or_else(|e| e.into_inner());
    if slot.is_none() {
        if cmd & 1 == 0 {
            RESULT.store(4, Relaxed);
            return;
        }
        *slot = Some(Run {
            last: now,
            first: now,
            frames: Vec::with_capacity(12000),
            marks: vec![],
            ram: 0,
            vram: 0,
            pressure: 0,
            next: 0,
        });
        LEFT.store(60, Relaxed);
        MARKS.store(0, Relaxed);
        return;
    }
    let r = slot.as_mut().unwrap();
    let elapsed = now.saturating_duration_since(r.first).as_millis() as u64;
    let ms = now.saturating_duration_since(r.last).as_secs_f32() * 1000.;
    r.last = now;
    if ms > 0. {
        r.frames.push(ms)
    }
    if elapsed >= r.next {
        r.ram = r
            .ram
            .max(super::perf::physical_memory().unwrap_or_default().0 >> 20);
        r.vram = r
            .vram
            .max(crate::cardmem::figures().map_or(0, |f| f.used) >> 20);
        r.pressure = r.pressure.max(crate::cardmem::pressure_level());
        r.next = elapsed + 500;
    }
    if cmd & 2 != 0 && r.marks.len() < 128 {
        r.marks.push(format!("{elapsed},{ms:.2},{}", snapshot()));
        MARKS.store(r.marks.len() as u32, Relaxed);
    }
    if cmd & 1 == 0 && elapsed < 60000 && r.frames.len() < 60000 {
        LEFT.store(60 - (elapsed / 1000) as u32, Relaxed);
        return;
    }
    let run = slot.take().unwrap();
    LEFT.store(0, Relaxed);
    RESULT.store(1, Relaxed);
    let counts = crate::pipeline::preview_counts();
    let shaders = crate::shader_cache::stats();
    let rt = super::perf::lighting_label();
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    if std::thread::Builder::new()
        .name("zarl-report".into())
        .spawn(move || {
            let [missing,damaged,refused,failed] = crate::pipeline::preview_rejections();
            let (pool,evictions)=crate::pager::preview_pool();
            let report = format!(
                "{} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {missing} {damaged} {refused} {failed} {pool} {evictions} {}\n{}",
                id,
                metrics(&run.frames),
                run.ram,
                run.vram,
                run.pressure,
                counts[0],
                counts[1],
                counts[2],
                shaders.0,
                shaders.1,
                run.marks.len(),
                rt.replace(' ', "_"),
                std::process::id(),
                option_env!("ZARL_BUILD_ID").unwrap_or("preview"),
                crate::rt::preview_refusals(),
                INITIALIZED.load(Relaxed),
                run.marks.join("\n")
            );
            let result = save(id, &report);
            tracing::info!(?result, "ZARL benchmark completed");
            RESULT.store(if result.is_ok() { 2 } else { 3 }, Relaxed);
        })
        .is_err()
    {
        RESULT.store(3, Relaxed)
    }
}
fn metrics(times: &[f32]) -> String {
    let total = times.iter().map(|&x| x as f64).sum::<f64>();
    let low = super::perf::frame_lows(times.iter().copied()).map_or(0., |v| 1000. / v[0]);
    format!(
        "{} {:.0} {:.2} {:.2} {}",
        times.len(),
        total,
        1000. * times.len() as f64 / total.max(0.001),
        low,
        times.iter().filter(|&&t| t > 50.).count()
    )
}
fn save(id: u128, report: &str) -> std::io::Result<()> {
    let root =
        std::path::PathBuf::from(std::env::var_os("APPDATA").ok_or(std::io::ErrorKind::NotFound)?)
            .join("app.zarl.city/benchmarks");
    std::fs::create_dir_all(&root)?;
    let tmp = root.join(format!("{id}.tmp"));
    std::fs::write(&tmp, report)?;
    std::fs::rename(tmp, root.join(format!("{id}.run")))
}
#[test]
fn rendered_metrics() {
    assert_eq!(metrics(&[20.; 100]), "100 2000 50.00 50.00 0");
    assert_eq!(metrics(&[100.]), "1 100 10.00 0.00 1");
}
