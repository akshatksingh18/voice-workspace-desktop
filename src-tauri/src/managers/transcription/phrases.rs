//! Early phrase recognition for the full-recording mode: each finished phrase
//! is decoded at a pause while the key is still held, so release only
//! decodes the audio after the last pause.
//!
//! The recorder passes only frames its voice detector keeps, so a pause shows
//! up as frames that stop arriving. The frames fed here are exactly the
//! recording's samples; `finish` checks that before trusting the result.

use std::time::{Duration, Instant};

use log::info;
use transcribe_cpp::{RunOptions, Transcript};

use super::TranscriptionManager;
use crate::engine_supervisor::{CancelMark, EngineError};

const RATE: usize = 16_000;
/// No frame for this long (on top of the voice detector's hangover) is a pause.
const PAUSE: Duration = Duration::from_millis(200);
/// How often the stream worker checks for a pause while no frames arrive.
pub(super) const POLL: Duration = Duration::from_millis(50);
/// A phrase is decoded early only once it holds this much audio, so short
/// hesitations do not split sentences into fragments.
const MIN_PHRASE_SAMPLES: usize = 3 * RATE;
/// A very short final phrase is padded with silence to this length, as a
/// short recording is.
const MIN_TAIL_SAMPLES: usize = RATE * 5 / 4;
/// Two sides of a pause are not decoded together beyond this length, so a
/// release never waits for a long decode.
const MAX_JOINED_SAMPLES: usize = RATE * 20;

pub(super) struct PhraseDecode<'a> {
    tm: &'a TranscriptionManager,
    /// Every phrase's run stops with one cancel.
    mark: CancelMark,
    run_options: RunOptions,
    model_id: String,
    audio: Vec<f32>,
    /// Samples already decoded into `transcripts`.
    decoded: usize,
    /// Where the audio of the last entry in `transcripts` starts.
    last_start: usize,
    transcripts: Vec<Transcript>,
    early_decode: Duration,
    last_feed: Instant,
    /// The first run that failed or was cancelled; nothing more is decoded.
    failure: Option<EngineError>,
}

impl<'a> PhraseDecode<'a> {
    pub(super) fn new(
        tm: &'a TranscriptionManager,
        mark: CancelMark,
        run_options: RunOptions,
        model_id: &str,
    ) -> Self {
        Self {
            tm,
            mark,
            run_options,
            model_id: model_id.to_string(),
            audio: Vec::new(),
            decoded: 0,
            last_start: 0,
            transcripts: Vec::new(),
            early_decode: Duration::ZERO,
            last_feed: Instant::now(),
            failure: None,
        }
    }

    pub(super) fn push(&mut self, pcm: Vec<f32>) {
        self.audio.extend_from_slice(&pcm);
        self.last_feed = Instant::now();
    }

    /// Called when no frame arrived for a poll interval: decodes the phrase
    /// so far if the speaker paused after enough audio.
    pub(super) fn tick(&mut self) {
        if self.failure.is_some()
            || self.audio.len() - self.decoded < MIN_PHRASE_SAMPLES
            || self.last_feed.elapsed() < PAUSE
        {
            return;
        }
        let started = Instant::now();
        match self.decode_next() {
            Ok(()) => {
                self.decoded = self.audio.len();
                self.early_decode += started.elapsed();
            }
            Err(e) => {
                info!("Early phrase decoding stopped: {}", e);
                self.failure = Some(e);
            }
        }
    }

    /// Decodes the last phrase. Every phrase's transcript in order; `Ok(None)`
    /// when the result can't be trusted and the recording should be decoded
    /// whole instead; `Err(Cancelled)` when the user cancelled.
    pub(super) fn finish(
        mut self,
        recorded_samples: usize,
    ) -> Result<Option<Vec<Transcript>>, EngineError> {
        match self.failure.take() {
            Some(EngineError::Cancelled) => return Err(EngineError::Cancelled),
            Some(_) => return Ok(None),
            None => {}
        }
        if self.audio.len() != recorded_samples {
            info!(
                "Early phrases saw {} of the recording's {} samples; transcribing it whole",
                self.audio.len(),
                recorded_samples
            );
            return Ok(None);
        }
        let started = Instant::now();
        let tail_samples = self.audio.len() - self.decoded;
        if tail_samples > 0 {
            match self.decode_next() {
                Ok(()) => {}
                Err(EngineError::Cancelled) => return Err(EngineError::Cancelled),
                Err(e) => {
                    info!(
                        "Early phrases' last phrase failed ({}); transcribing whole",
                        e
                    );
                    return Ok(None);
                }
            }
        }
        info!(
            "early_chunks count={} early_audio_ms={} early_decode_ms={} tail_audio_ms={} tail_decode_ms={}",
            self.transcripts.len().saturating_sub(usize::from(tail_samples > 0)),
            self.decoded * 1000 / RATE,
            self.early_decode.as_millis(),
            tail_samples * 1000 / RATE,
            started.elapsed().as_millis()
        );
        Ok(Some(self.transcripts))
    }

    /// Decodes the audio after `decoded` and adds its transcript. When the
    /// pause before it fell inside a sentence ("moved to … three thirty") or a
    /// number ("HTTP four … twenty-nine"), both sides are decoded as one
    /// phrase, because the recognizer ends a cut phrase with a full stop.
    fn decode_next(&mut self) -> Result<(), EngineError> {
        let joinable = self.audio.len() - self.last_start <= MAX_JOINED_SAMPLES;
        let last = self.transcripts.last().filter(|_| joinable);
        // Known from the first side alone, so this costs no extra decode.
        if last.is_some_and(|last| is_unfinished(&last.text)) {
            return self.decode_joined();
        }
        let mut phrase = self.audio[self.decoded..].to_vec();
        if phrase.len() < MIN_TAIL_SAMPLES {
            phrase.resize(MIN_TAIL_SAMPLES, 0.0);
        }
        let next = self.run(phrase)?;
        let last = self.transcripts.last().filter(|_| joinable);
        if last.is_some_and(|last| {
            splits_number(&last.text, &next.text) || carries_on(&last.text, &next.text)
        }) {
            return self.decode_joined();
        }
        self.last_start = self.decoded;
        self.transcripts.push(next);
        Ok(())
    }

    /// Replaces the last transcript with one of its audio and all after it.
    fn decode_joined(&mut self) -> Result<(), EngineError> {
        info!("A pause fell inside a sentence; decoding both sides together");
        let whole = self.run(self.audio[self.last_start..].to_vec())?;
        self.transcripts.pop();
        self.transcripts.push(whole);
        Ok(())
    }

    fn run(&self, pcm: Vec<f32>) -> Result<Transcript, EngineError> {
        self.tm
            .run_batch(self.mark, pcm, &self.run_options, &self.model_id)
    }
}

fn bare(word: &str) -> String {
    word.trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase()
}

/// Whether a phrase stops where an English sentence rarely does: at a comma or
/// after a word that needs another ("moved to."). A real ending ("the one I
/// asked about.") costs nothing, as the joined audio still reads as two
/// sentences.
fn is_unfinished(phrase: &str) -> bool {
    const LEADS_ON: &[&str] = &[
        "a", "about", "an", "and", "are", "as", "at", "be", "because", "but", "by", "called",
        "can", "could", "for", "from", "had", "has", "have", "if", "in", "into", "is", "its", "my",
        "named", "of", "on", "or", "our", "should", "so", "than", "that", "the", "their", "to",
        "uh", "um", "was", "we", "were", "when", "where", "whether", "which", "while", "will",
        "with", "would", "your",
    ];
    let phrase = phrase.trim_end();
    if phrase.ends_with(['?', '!']) {
        return false;
    }
    phrase.ends_with(',')
        || phrase
            .split_whitespace()
            .last()
            .is_some_and(|last| LEADS_ON.contains(&bare(last).as_str()))
}

/// Whether `after` only makes sense as the rest of the sentence in `before`:
/// "percent" after a number, or a verb that opens no question ("the new
/// version. Is ready to go.").
fn carries_on(before: &str, after: &str) -> bool {
    const VERBS: &[&str] = &[
        "are", "can", "had", "has", "is", "should", "was", "were", "will",
    ];
    if before.trim_end().ends_with(['?', '!']) {
        return false;
    }
    let first = after
        .split_whitespace()
        .next()
        .map(bare)
        .unwrap_or_default();
    if first == "percent" {
        return before
            .split_whitespace()
            .last()
            .is_some_and(|last| bare(last).chars().all(|c| c.is_ascii_digit()));
    }
    let asks = after
        .split_inclusive(['.', '?', '!'])
        .next()
        .is_some_and(|sentence| sentence.ends_with('?'));
    !before.trim().is_empty() && VERBS.contains(&first.as_str()) && !asks
}

/// Whether a phrase ending in `before` and one starting with `after` look like
/// one spoken number cut by a pause. "for" and "to" are how a lone "four" and
/// "two" are often written.
fn splits_number(before: &str, after: &str) -> bool {
    const NUMBER_WORDS: &[&str] = &[
        "zero",
        "oh",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
        "twenty",
        "thirty",
        "forty",
        "fifty",
        "sixty",
        "seventy",
        "eighty",
        "ninety",
        "hundred",
        "thousand",
        "million",
        "billion",
        "point",
    ];
    let is_number = |word: &str| {
        word.starts_with(|c: char| c.is_ascii_digit())
            || word.split('-').all(|part| NUMBER_WORDS.contains(&part))
    };
    let (Some(last), Some(first)) = (
        before.split_whitespace().last().map(bare),
        after.split_whitespace().next().map(bare),
    ) else {
        return false;
    };
    // The recognizer often ends a cut phrase with a full stop ("HTTP for."), so
    // one proves nothing; decoding together again is harmless if it was real.
    !before.trim_end().ends_with(['?', '!'])
        && is_number(&first)
        && (is_number(&last) || matches!(last.as_str(), "for" | "to"))
}

#[cfg(test)]
mod tests {
    use super::{carries_on, is_unfinished, splits_number};

    #[test]
    fn a_phrase_that_stops_mid_sentence_is_noticed() {
        for phrase in [
            "The meeting has moved to.",
            "We planned it for Tuesday but.",
            "Look for the option called.",
            "When everything is green,",
            "The best way to solve this is, um.",
        ] {
            assert!(is_unfinished(phrase), "{phrase}");
        }
        for phrase in [
            "The build is green.",
            "What is it about?",
            "Send the report",
            "",
        ] {
            assert!(!is_unfinished(phrase), "{phrase}");
        }
    }

    #[test]
    fn a_phrase_that_continues_the_last_one_is_noticed() {
        assert!(carries_on("The new version of the app.", "Is ready to go."));
        assert!(carries_on("Errors went up by 15.", "Percent this week."));
        for (before, after) in [
            ("I finished the app.", "Is it ready to go? Tell me."),
            ("I finished the app.", "The tests are green."),
            ("Is it done?", "Will ask."),
            ("It was a good year.", "Percent signs look odd."),
            ("", "Is ready."),
        ] {
            assert!(!carries_on(before, after), "{before} | {after}");
        }
    }

    #[test]
    fn a_pause_inside_a_number_is_noticed() {
        for (before, after) in [
            ("The API returned HTTP for", "29 set the retry timeout."),
            ("The API returned HTTP for.", "29 set the retry timeout."),
            ("The API returned HTTP four", "twenty-nine."),
            ("The estimate is twelve", "point five percent."),
            ("It costs 2", "thousand rupees."),
        ] {
            assert!(splits_number(before, after), "{before} | {after}");
        }
        for (before, after) in [
            ("Do we meet at 3?", "30 people are coming."),
            ("Send it to", "Sam."),
            ("Use version 2.1,", "not 2.10."),
            ("Open the file", "2 times."),
            ("", "29"),
            ("four", ""),
        ] {
            assert!(!splits_number(before, after), "{before} | {after}");
        }
    }
}
