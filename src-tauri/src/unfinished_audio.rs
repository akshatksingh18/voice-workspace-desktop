//! A dictation's audio on disk while it is being recorded, so a crash in the
//! middle does not lose it. The file is deleted when the dictation ends in
//! any normal way; one that is still there at the next start is added to
//! History and transcribed.

use log::{info, warn};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

const PREFIX: &str = "unfinished-";
const EXTENSION: &str = "pcm";
const SAMPLE_RATE: usize = 16_000;

/// One recording's audio so far (16 kHz mono, 16-bit). Dropping it deletes
/// the file.
pub struct UnfinishedAudio {
    path: PathBuf,
    /// Opened with the first audio, so starting a recording never waits for
    /// the disk. `None` again after a write failed: the recording goes on
    /// without its copy.
    file: Option<BufWriter<File>>,
    started: bool,
    since_flush: usize,
}

impl UnfinishedAudio {
    pub fn new(recordings_dir: &Path) -> Self {
        let name = format!(
            "{PREFIX}{}.{EXTENSION}",
            chrono::Utc::now().timestamp_millis()
        );
        Self {
            path: recordings_dir.join(name),
            file: None,
            started: false,
            since_flush: 0,
        }
    }

    /// Adds audio, handing it to the system once a second.
    pub fn write(&mut self, samples: &[f32]) {
        if !self.started {
            self.started = true;
            match File::create(&self.path) {
                Ok(file) => self.file = Some(BufWriter::new(file)),
                Err(e) => warn!("Could not keep a copy of the recording: {e}"),
            }
        }
        let Some(file) = self.file.as_mut() else {
            return;
        };
        self.since_flush += samples.len();
        let flush = self.since_flush >= SAMPLE_RATE;
        let mut written = samples.iter().try_for_each(|sample| {
            let sample = (sample.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
            file.write_all(&sample.to_le_bytes())
        });
        if flush {
            self.since_flush = 0;
            written = written.and_then(|()| file.flush());
        }
        if let Err(e) = written {
            warn!("Could not keep a copy of the recording: {e}");
            self.file = None;
        }
    }
}

impl Drop for UnfinishedAudio {
    fn drop(&mut self) {
        // Closed first: Windows does not delete an open file.
        self.file = None;
        if self.started {
            if let Err(e) = std::fs::remove_file(&self.path) {
                if e.kind() != std::io::ErrorKind::NotFound {
                    warn!("Could not delete the recording's copy: {e}");
                }
            }
        }
    }
}

/// The recordings a crash left behind, oldest first. Called before the first
/// recording of this run can start.
pub fn left_behind(recordings_dir: &Path) -> Vec<PathBuf> {
    let Ok(files) = std::fs::read_dir(recordings_dir) else {
        return Vec::new();
    };
    let mut left: Vec<PathBuf> = files
        .flatten()
        .map(|file| file.path())
        .filter(|path| {
            path.extension().is_some_and(|e| e == EXTENSION)
                && path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with(PREFIX))
        })
        .collect();
    left.sort();
    left
}

/// Hands each recording in `left` to `keep`, and deletes it once `keep`
/// succeeded. Less than a second of audio is only deleted.
pub fn recover(left: Vec<PathBuf>, mut keep: impl FnMut(Vec<f32>) -> anyhow::Result<()>) {
    for path in left {
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(e) => {
                warn!("Could not read a recording a crash left: {e}");
                continue;
            }
        };
        let samples: Vec<f32> = bytes
            .chunks_exact(2)
            .map(|two| i16::from_le_bytes([two[0], two[1]]) as f32 / i16::MAX as f32)
            .collect();
        if samples.len() >= SAMPLE_RATE {
            if let Err(e) = keep(samples) {
                warn!("Could not keep a recording a crash left: {e:#}");
                continue;
            }
            info!("Added a recording a crash left to History");
        }
        if let Err(e) = std::fs::remove_file(&path) {
            warn!("Could not delete a recording a crash left: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(dir: &Path) -> usize {
        std::fs::read_dir(dir).unwrap().count()
    }

    #[test]
    fn a_finished_recording_leaves_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let mut audio = UnfinishedAudio::new(dir.path());
        assert_eq!(files(dir.path()), 0);
        audio.write(&[0.5; 512]);
        assert_eq!(files(dir.path()), 1);
        drop(audio);
        assert_eq!(files(dir.path()), 0);

        // One that never got any audio has no file to delete.
        drop(UnfinishedAudio::new(dir.path()));
        assert_eq!(files(dir.path()), 0);
    }

    #[test]
    fn a_crash_keeps_what_was_recorded() {
        let dir = tempfile::tempdir().unwrap();
        let mut audio = UnfinishedAudio::new(dir.path());
        for _ in 0..40 {
            audio.write(&[0.5; 512]);
        }
        // What a crash leaves: the file, without its last unwritten part.
        let left = std::fs::read(&audio.path).unwrap();
        let path = audio.path.clone();
        drop(audio);
        std::fs::write(&path, &left).unwrap();
        // Other files in the folder are not touched.
        std::fs::write(dir.path().join("handy-1.wav"), b"x").unwrap();

        // Kept for the next start when it could not be saved.
        recover(left_behind(dir.path()), |_| anyhow::bail!("no space"));
        assert_eq!(files(dir.path()), 2);

        let mut kept = Vec::new();
        recover(left_behind(dir.path()), |samples| {
            kept.push(samples);
            Ok(())
        });
        assert_eq!(kept.len(), 1);
        assert!(kept[0].len() >= SAMPLE_RATE && kept[0].len() <= 40 * 512);
        assert!((kept[0][0] - 0.5).abs() < 0.001);
        assert_eq!(files(dir.path()), 1);
    }

    #[test]
    fn a_moment_of_audio_is_not_kept() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("unfinished-5.pcm"), [0u8; 1000]).unwrap();
        recover(left_behind(dir.path()), |_| panic!("too short to keep"));
        assert_eq!(files(dir.path()), 0);
    }
}
