//! Linux resource sampling on the web worker, independent of the audio stream.
use rustix::{
    fs::statvfs,
    time::{ClockId, clock_gettime},
};
use serde::Serialize;
use std::{
    fs,
    path::Path,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Serialize)]
pub(super) struct Storage {
    total_bytes: u64,
    used_bytes: u64,
    available_bytes: u64,
}

fn project_storage(path: &Path) -> Option<Storage> {
    for dir in path.ancestors() {
        match statvfs(dir) {
            Ok(s) => {
                return Some(Storage {
                    total_bytes: s.f_blocks.checked_mul(s.f_frsize)?,
                    used_bytes: s.f_blocks.checked_sub(s.f_bfree)?.checked_mul(s.f_frsize)?,
                    available_bytes: s.f_bavail.checked_mul(s.f_frsize)?,
                });
            }
            Err(rustix::io::Errno::NOENT) => continue,
            Err(_) => return None,
        }
    }
    None
}

#[derive(Clone, Copy, Serialize)]
pub(super) struct Report {
    process_cpu_percent: Option<f64>,
    resident_bytes: Option<u64>,
    project_storage: Option<Storage>,
}

#[derive(Default)]
pub(super) struct Sampler {
    last: Option<(Instant, f64, Report)>,
}

impl Sampler {
    pub fn read(&mut self) -> Report {
        let now = Instant::now();
        if let Some((at, _, report)) = self.last
            && now.duration_since(at) < Duration::from_secs(1)
        {
            return report;
        }
        let clock = clock_gettime(ClockId::ProcessCPUTime);
        let cpu = clock.tv_sec as f64 + clock.tv_nsec as f64 / 1e9;
        let process_cpu_percent = self.last.and_then(|(at, prev, _)| {
            let elapsed = now.duration_since(at).as_secs_f64();
            (elapsed <= 5.0).then(|| 100.0 * (cpu - prev) / elapsed)
        });
        let report = Report {
            process_cpu_percent,
            resident_bytes: fs::read_to_string("/proc/self/status").ok().and_then(|s| {
                s.lines()
                    .find_map(|line| line.strip_prefix("VmRSS:"))?
                    .split_whitespace()
                    .next()?
                    .parse::<u64>()
                    .ok()?
                    .checked_mul(1024)
            }),
            project_storage: crate::storage::data_dir()
                .ok()
                .and_then(|p| project_storage(&p)),
        };
        self.last = Some((now, cpu, report));
        report
    }
}
