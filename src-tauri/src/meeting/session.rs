//! Turns both sources' utterances into transcript blocks: a queue of
//! transcription jobs, worked through one at a time behind dictation.
//!
//! A newer version of an utterance replaces an older provisional one still
//! waiting, so a slow laptop skips stale partial text instead of falling
//! behind; final versions are never dropped. The runtime holds each job back
//! while dictation is using the engine (dictation keeps priority).

use std::collections::VecDeque;

use super::blocks::{BlockChange, BlockEngine, Source, Utterance};
use super::segmenter::UtteranceAudio;
use crate::managers::meetings::Gap;

/// With more jobs than this waiting, provisional ones are skipped: only final
/// text is worth the engine's time when it is behind.
pub const MAX_BACKLOG_FOR_PROVISIONAL: usize = 3;

/// The speech engine as the meeting sees it.
pub trait Transcriber {
    fn transcribe(&self, audio: Vec<f32>) -> anyhow::Result<String>;
}

#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    pub source: Source,
    pub audio: UtteranceAudio,
}

#[derive(Debug, Default)]
pub struct JobQueue {
    jobs: VecDeque<Job>,
}

impl JobQueue {
    pub fn push(&mut self, job: Job) {
        let (source, id) = (job.source, job.audio.id);
        self.jobs
            .retain(|j| !(j.source == source && j.audio.id == id && !j.audio.is_final));
        self.jobs.push_back(job);
    }

    /// The next job worth doing, oldest first.
    pub fn pop(&mut self) -> Option<Job> {
        while let Some(job) = self.jobs.pop_front() {
            if job.audio.is_final || self.jobs.len() < MAX_BACKLOG_FOR_PROVISIONAL {
                return Some(job);
            }
        }
        None
    }

    pub fn len(&self) -> usize {
        self.jobs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.jobs.is_empty()
    }
}

/// What one job did: its block changes, and the gap to show when a final
/// utterance could not be transcribed.
#[derive(Debug, Default, PartialEq)]
pub struct JobOutcome {
    pub changes: Vec<BlockChange>,
    pub failure: Option<Gap>,
}

/// Transcribes one job and applies it to the blocks. Speakers are the
/// source's default ("you" or "others") until diarization labels them.
pub fn run_job(job: Job, engine: &mut BlockEngine, transcriber: &dyn Transcriber) -> JobOutcome {
    let Job { source, audio } = job;
    let (start_ms, end_ms, is_final, id) = (audio.start_ms, audio.end_ms, audio.is_final, audio.id);
    let utterance = |text: String| Utterance {
        source,
        id,
        speaker_key: source.default_speaker().to_string(),
        text,
        start_ms,
        end_ms,
        is_final,
    };
    match transcriber.transcribe(audio.samples) {
        Ok(text) => JobOutcome {
            changes: engine.apply(utterance(text.trim().to_string())),
            failure: None,
        },
        // Empty final text retracts the utterance's provisional text, so it
        // is not left looking live; the gap says what is missing.
        Err(error) if is_final => JobOutcome {
            changes: engine.apply(utterance(String::new())),
            failure: Some(Gap {
                source,
                start_ms,
                end_ms,
                reason: format!("{error:#}"),
            }),
        },
        // A failed provisional version changes nothing; the final one follows.
        Err(_) => JobOutcome::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake {
        fail: bool,
    }

    impl Transcriber for Fake {
        fn transcribe(&self, audio: Vec<f32>) -> anyhow::Result<String> {
            if self.fail {
                anyhow::bail!("engine stopped");
            }
            Ok(format!("{} words", audio.len()))
        }
    }

    fn job(source: Source, id: u64, len: usize, is_final: bool) -> Job {
        Job {
            source,
            audio: UtteranceAudio {
                id,
                samples: vec![0.0; len],
                start_ms: id * 1000,
                end_ms: id * 1000 + 500,
                is_final,
            },
        }
    }

    #[test]
    fn a_newer_version_replaces_a_waiting_provisional_one() {
        let mut queue = JobQueue::default();
        queue.push(job(Source::Mic, 1, 10, false));
        queue.push(job(Source::System, 1, 10, false));
        queue.push(job(Source::Mic, 1, 20, false));
        queue.push(job(Source::Mic, 1, 30, true));
        let order: Vec<_> = std::iter::from_fn(|| queue.pop())
            .map(|j| (j.source, j.audio.samples.len(), j.audio.is_final))
            .collect();
        assert_eq!(
            order,
            vec![(Source::System, 10, false), (Source::Mic, 30, true)]
        );
    }

    #[test]
    fn a_backlog_skips_provisional_jobs_but_never_final_ones() {
        let mut queue = JobQueue::default();
        for id in 1..=5 {
            queue.push(job(Source::System, id, 10, false));
            queue.push(job(Source::Mic, id, 10, true));
        }
        let popped: Vec<_> = std::iter::from_fn(|| queue.pop()).collect();
        assert_eq!(popped.iter().filter(|j| j.audio.is_final).count(), 5);
        assert!(popped.iter().filter(|j| !j.audio.is_final).count() < 5);
    }

    #[test]
    fn a_job_becomes_a_block() {
        let mut engine = BlockEngine::new();
        let outcome = run_job(
            job(Source::Mic, 1, 4, true),
            &mut engine,
            &Fake { fail: false },
        );
        assert_eq!(outcome.changes.len(), 1);
        assert_eq!(outcome.failure, None);
        assert_eq!(engine.blocks()[0].text, "4 words");
        assert_eq!(engine.blocks()[0].speaker_key, "you");
    }

    #[test]
    fn a_failed_final_job_is_a_gap_and_clears_its_live_text() {
        let (ok, broken) = (Fake { fail: false }, Fake { fail: true });
        let mut engine = BlockEngine::new();
        run_job(job(Source::System, 1, 4, false), &mut engine, &ok);
        assert_eq!(engine.blocks().len(), 1);
        assert_eq!(
            run_job(job(Source::System, 1, 8, false), &mut engine, &broken),
            JobOutcome::default()
        );
        let outcome = run_job(job(Source::System, 1, 8, true), &mut engine, &broken);
        assert_eq!(outcome.failure.map(|gap| gap.source), Some(Source::System));
        assert!(
            matches!(outcome.changes.as_slice(), [BlockChange::Retract { .. }]),
            "the saved provisional text is retracted too"
        );
        assert!(engine.blocks().is_empty());
    }
}
