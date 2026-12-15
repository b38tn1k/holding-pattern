//! Stereo master capture. Only the audio callback produces packets.
use std::{
    fs::{self, File},
    io::{self, BufWriter},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering::SeqCst},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use concurrent_queue::ConcurrentQueue;
use engine::SAMPLE_RATE;

pub const PACKET_FRAMES: usize = 128;
type Packet = ([i16; PACKET_FRAMES * 2], usize);

pub struct Capture {
    queue: ConcurrentQueue<Packet>,
    enabled: AtomicBool,
    producing: AtomicBool,
    overflow: AtomicBool,
    frames: AtomicU64,
}

impl Default for Capture {
    fn default() -> Self {
        Self {
            queue: ConcurrentQueue::bounded(512),
            enabled: false.into(),
            producing: false.into(),
            overflow: false.into(),
            frames: 0.into(),
        }
    }
}

impl Capture {
    pub fn begin_packet(&self) -> bool {
        if !self.enabled.load(SeqCst) {
            return false;
        }
        self.producing.store(true, SeqCst);
        if self.enabled.load(SeqCst) {
            return true;
        }
        self.producing.store(false, SeqCst);
        false
    }

    pub fn commit(&self, samples: [i16; PACKET_FRAMES * 2], frames: usize) {
        if self.queue.push((samples, frames)).is_err() {
            self.overflow.store(true, SeqCst);
            self.enabled.store(false, SeqCst);
        } else {
            self.frames.fetch_add(frames as u64, SeqCst);
        }
        self.producing.store(false, SeqCst);
    }
}

pub struct Take {
    capture: Arc<Capture>,
    worker: Option<JoinHandle<io::Result<()>>>,
}

impl Take {
    pub fn start(path: PathBuf, capture: Arc<Capture>) -> io::Result<Self> {
        let parent = path.parent().unwrap_or(Path::new("."));
        if path.exists() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
        let mut temp_name = path.as_os_str().to_owned();
        temp_name.push(".part");
        let temp = PathBuf::from(temp_name);
        let file = File::create_new(&temp)?;
        let writer = hound::WavWriter::new(
            BufWriter::new(file.try_clone()?),
            hound::WavSpec {
                channels: 2,
                sample_rate: SAMPLE_RATE,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )
        .map_err(io::Error::other)?;
        while capture.queue.pop().is_ok() {}
        capture.frames.store(0, SeqCst);
        capture.overflow.store(false, SeqCst);
        capture.enabled.store(true, SeqCst);
        let shared = capture.clone();
        let destination = path.clone();
        let worker = thread::spawn(move || {
            let mut writer = writer;
            let result = (|| {
                loop {
                    let finished = !shared.enabled.load(SeqCst) && !shared.producing.load(SeqCst);
                    if let Ok((samples, frames)) = shared.queue.pop() {
                        if u64::from(writer.duration()) + frames as u64
                            > (u64::from(u32::MAX) - 44) / 4
                        {
                            return Err(io::Error::other("WAV size limit reached"));
                        }
                        for &sample in &samples[..2 * frames] {
                            writer.write_sample(sample).map_err(io::Error::other)?;
                        }
                    } else if finished {
                        break;
                    } else {
                        thread::sleep(Duration::from_millis(5));
                    }
                }
                writer.finalize().map_err(io::Error::other)?;
                file.sync_all()?;
                if shared.overflow.load(SeqCst) {
                    return Err(io::Error::other("recording buffer filled"));
                }
                if shared.frames.load(SeqCst) == 0 {
                    return Err(io::Error::other("no audio captured"));
                }
                use rustix::fs::{CWD, RenameFlags, renameat_with};
                renameat_with(CWD, &temp, CWD, &destination, RenameFlags::NOREPLACE)?;
                let parent = destination
                    .parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .unwrap_or(Path::new("."));
                File::open(parent)?.sync_all()?;
                Ok(())
            })();
            shared.enabled.store(false, SeqCst);
            result
        });
        Ok(Self {
            capture,
            worker: Some(worker),
        })
    }

    pub fn seconds(&self) -> u64 {
        self.capture.frames.load(SeqCst) / u64::from(SAMPLE_RATE)
    }
    pub fn ended(&self) -> bool {
        self.worker.as_ref().is_none_or(|w| w.is_finished())
    }
    pub fn finish(&mut self) -> io::Result<()> {
        self.capture.enabled.store(false, SeqCst);
        if let Some(worker) = self.worker.take() {
            worker
                .join()
                .map_err(|_| io::Error::other("recorder thread failed"))??;
        }
        while self.capture.producing.load(SeqCst) {
            thread::yield_now();
        }
        Ok(())
    }
}

impl Drop for Take {
    fn drop(&mut self) {
        let _ = self.finish();
    }
}

pub fn recordings_dir() -> io::Result<PathBuf> {
    Ok(crate::storage::data_dir()?.join("recordings"))
}

pub fn available_mib(path: &Path) -> io::Result<u64> {
    let fs = rustix::fs::statvfs(path)?;
    Ok(fs.f_bavail.saturating_mul(fs.f_frsize) / 1048576)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stop_drains_partial_packet_and_publication_preserves_existing_destination() {
        let dir = std::env::temp_dir().join(format!("pg-master-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("take.wav");
        let capture = Arc::new(Capture::default());
        let mut samples = [0; PACKET_FRAMES * 2];
        samples[..4].copy_from_slice(&[-13, 21, 34, -55]);
        let mut take = Take::start(path.clone(), capture.clone()).unwrap();
        assert!(capture.begin_packet());
        // Stop while the audio producer still owns the last packet.
        let closing = thread::spawn(move || take.finish());
        while capture.enabled.load(SeqCst) {
            thread::yield_now();
        }
        capture.commit(samples, 2);
        closing.join().unwrap().unwrap();
        let wav = hound::WavReader::open(&path).unwrap();
        assert_eq!(
            wav.into_samples::<i16>()
                .collect::<Result<Vec<_>, _>>()
                .unwrap(),
            samples[..4]
        );
        assert!(Take::start(path.clone(), capture.clone()).is_err());
        let collision = dir.join("collision.wav");
        let mut take = Take::start(collision.clone(), capture.clone()).unwrap();
        assert!(capture.begin_packet());
        capture.commit(samples, 2);
        fs::write(&collision, b"existing file").unwrap();
        assert!(take.finish().is_err());
        assert_eq!(fs::read(collision).unwrap(), b"existing file");
        fs::remove_dir_all(dir).unwrap();
    }
}
