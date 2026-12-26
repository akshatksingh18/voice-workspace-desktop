//! Cuts one source's continuous meeting audio into utterances for the
//! transcriber: speech between pauses, sent provisionally while it goes on and
//! finally once a pause (or the length cap) ends it.
//!
//! The voice detector's per-frame decision comes in from outside, so this works
//! with any detector and is tested without a model. Times count from the
//! session start on the 16 kHz sample clock, so both sources share one timebase.

/// Speech must last this long before an utterance opens (drops clicks).
pub const ONSET_MS: u64 = 90;
/// Audio kept from before the onset, so first syllables are not clipped.
pub const PREROLL_MS: u64 = 300;
/// A pause this long ends the utterance.
pub const END_SILENCE_MS: u64 = 700;
/// While speech goes on, a provisional version is sent this often.
pub const PROVISIONAL_EVERY_MS: u64 = 1_500;
/// An utterance is cut here even without a pause, to bound latency and memory.
pub const MAX_UTTERANCE_MS: u64 = 20_000;

const RATE: u64 = 16_000;

fn ms_to_samples(ms: u64) -> usize {
    (ms * RATE / 1000) as usize
}

fn samples_to_ms(samples: usize) -> u64 {
    samples as u64 * 1000 / RATE
}

/// Audio of one utterance as it stands, for the transcriber.
#[derive(Clone, Debug, PartialEq)]
pub struct UtteranceAudio {
    /// Counts up from 1 for this source.
    pub id: u64,
    pub samples: Vec<f32>,
    pub start_ms: u64,
    pub end_ms: u64,
    pub is_final: bool,
}

#[derive(Debug)]
pub struct Segmenter {
    frame: usize,
    /// Samples since the session started.
    clock: usize,
    pending: Vec<f32>,
    /// Recent audio while no utterance is open, for the pre-roll.
    preroll: Vec<f32>,
    voiced_run: usize,
    silent_run: usize,
    open: Option<Open>,
    next_id: u64,
    provisional_every: usize,
}

#[derive(Debug)]
struct Open {
    id: u64,
    start: usize,
    samples: Vec<f32>,
    last_sent: usize,
}

impl Segmenter {
    /// `frame_samples` is the detector's frame size (512 for Silero at 16 kHz).
    pub fn new(frame_samples: usize) -> Self {
        Self {
            frame: frame_samples.max(1),
            clock: 0,
            pending: Vec::new(),
            preroll: Vec::new(),
            voiced_run: 0,
            silent_run: 0,
            open: None,
            next_id: 0,
            provisional_every: ms_to_samples(PROVISIONAL_EVERY_MS),
        }
    }

    /// Sends a provisional version this often instead.
    pub fn with_provisional_every(mut self, ms: u64) -> Self {
        self.provisional_every = ms_to_samples(ms);
        self
    }

    /// Takes 16 kHz mono audio; `is_voice` judges one detector frame. Returns
    /// the provisional and final utterances this audio produced, in order.
    pub fn push(
        &mut self,
        audio: &[f32],
        mut is_voice: impl FnMut(&[f32]) -> bool,
    ) -> Vec<UtteranceAudio> {
        self.pending.extend_from_slice(audio);
        let mut out = Vec::new();
        let whole = self.pending.len() / self.frame * self.frame;
        let frames: Vec<f32> = self.pending.drain(..whole).collect();
        for frame in frames.chunks(self.frame) {
            let voiced = is_voice(frame);
            self.step(frame, voiced, &mut out);
        }
        out
    }

    /// A gap in the audio (device change, dropped chunk): closes the open
    /// utterance and moves the clock on, so later times stay true.
    pub fn skip(&mut self, missing_ms: u64) -> Vec<UtteranceAudio> {
        // Samples short of a whole frame still took time to arrive.
        let partial = self.pending.len();
        let out = self.finish().into_iter().collect();
        self.clock += partial;
        self.clock += ms_to_samples(missing_ms);
        self.preroll.clear();
        self.voiced_run = 0;
        self.silent_run = 0;
        out
    }

    /// What was heard so far was not the start: drops the open utterance, but
    /// keeps the last of its sound for the next one.
    pub fn start_again(&mut self) {
        if let Some(open) = self.open.take() {
            let keep = ms_to_samples(PREROLL_MS) + ms_to_samples(ONSET_MS) + self.frame;
            let from = open.samples.len().saturating_sub(keep);
            self.preroll = open.samples[from..].to_vec();
            self.voiced_run = 0;
            self.silent_run = 0;
        }
    }

    /// Ends the session: the open utterance, if any, as final.
    pub fn finish(&mut self) -> Option<UtteranceAudio> {
        self.pending.clear();
        let open = self.open.take()?;
        Some(self.emit_final(open))
    }

    fn step(&mut self, frame: &[f32], voiced: bool, out: &mut Vec<UtteranceAudio>) {
        self.clock += frame.len();
        if voiced {
            self.voiced_run += frame.len();
            self.silent_run = 0;
        } else {
            self.silent_run += frame.len();
            self.voiced_run = 0;
        }

        let Some(open) = self.open.as_mut() else {
            self.preroll.extend_from_slice(frame);
            let keep = ms_to_samples(PREROLL_MS) + ms_to_samples(ONSET_MS) + self.frame;
            if self.preroll.len() > keep {
                let cut = self.preroll.len() - keep;
                self.preroll.drain(..cut);
            }
            if self.voiced_run >= ms_to_samples(ONSET_MS) {
                // Open with the onset frames and up to PREROLL_MS before them.
                let want = self.voiced_run + ms_to_samples(PREROLL_MS);
                let take = want.min(self.preroll.len());
                let samples = self.preroll[self.preroll.len() - take..].to_vec();
                self.next_id += 1;
                self.open = Some(Open {
                    id: self.next_id,
                    start: self.clock - take,
                    samples,
                    last_sent: 0,
                });
                self.preroll.clear();
            }
            return;
        };

        open.samples.extend_from_slice(frame);
        let too_long = open.samples.len() >= ms_to_samples(MAX_UTTERANCE_MS);
        if self.silent_run >= ms_to_samples(END_SILENCE_MS) || too_long {
            let open = self.open.take().expect("open above");
            out.push(self.emit_final(open));
            return;
        }
        if voiced && open.samples.len() - open.last_sent >= self.provisional_every {
            open.last_sent = open.samples.len();
            out.push(UtteranceAudio {
                id: open.id,
                samples: open.samples.clone(),
                start_ms: samples_to_ms(open.start),
                end_ms: samples_to_ms(open.start + open.samples.len()),
                is_final: false,
            });
        }
    }

    fn emit_final(&mut self, mut open: Open) -> UtteranceAudio {
        // Keep a short tail of the closing pause, drop the rest.
        let tail = self.silent_run.min(open.samples.len());
        let keep_tail = ms_to_samples(200).min(tail);
        open.samples
            .truncate(open.samples.len() - (tail - keep_tail));
        self.silent_run = 0;
        UtteranceAudio {
            id: open.id,
            start_ms: samples_to_ms(open.start),
            end_ms: samples_to_ms(open.start + open.samples.len()),
            samples: open.samples,
            is_final: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: usize = 512;

    /// Feeds `ms` of audio that the fake detector calls speech or silence.
    fn feed(seg: &mut Segmenter, ms: u64, speech: bool) -> Vec<UtteranceAudio> {
        let level = if speech { 0.5 } else { 0.0 };
        seg.push(&vec![level; ms_to_samples(ms)], |frame| frame[0] > 0.1)
    }

    #[test]
    fn speech_between_pauses_becomes_one_final_utterance() {
        let mut seg = Segmenter::new(FRAME);
        assert!(feed(&mut seg, 1000, false).is_empty());
        let during = feed(&mut seg, 1200, true);
        assert!(during.is_empty(), "shorter than one provisional period");
        let after = feed(&mut seg, 1000, false);
        assert_eq!(after.len(), 1);
        let u = &after[0];
        assert!(u.is_final);
        assert_eq!(u.id, 1);
        // Starts up to the pre-roll before the speech at 1000 ms.
        assert!((650..=1000).contains(&u.start_ms), "{}", u.start_ms);
        // Ends a little after the speech stopped at 2200 ms, not after the whole pause.
        assert!((2200..=2500).contains(&u.end_ms), "{}", u.end_ms);
    }

    #[test]
    fn long_speech_sends_provisional_versions_then_a_final() {
        let mut seg = Segmenter::new(FRAME);
        let during = feed(&mut seg, 5000, true);
        assert!(during.len() >= 2, "{}", during.len());
        assert!(during.iter().all(|u| !u.is_final && u.id == 1));
        assert!(during
            .windows(2)
            .all(|w| w[0].samples.len() < w[1].samples.len()));
        let after = feed(&mut seg, 1000, false);
        assert!(after[0].is_final && after[0].id == 1);
    }

    #[test]
    fn a_click_does_not_open_an_utterance() {
        let mut seg = Segmenter::new(FRAME);
        feed(&mut seg, 32, true);
        assert!(feed(&mut seg, 2000, false).is_empty());
        assert!(seg.finish().is_none());
    }

    #[test]
    fn a_short_breath_does_not_split_but_a_pause_does() {
        let mut seg = Segmenter::new(FRAME);
        feed(&mut seg, 800, true);
        feed(&mut seg, 300, false);
        feed(&mut seg, 800, true);
        let first = feed(&mut seg, 1000, false);
        assert_eq!(first.len(), 1, "breath kept inside");
        feed(&mut seg, 800, true);
        let second = feed(&mut seg, 1000, false);
        assert_eq!(second[0].id, 2);
    }

    #[test]
    fn nonstop_speech_is_cut_at_the_cap() {
        let mut seg = Segmenter::new(FRAME);
        let out = feed(&mut seg, MAX_UTTERANCE_MS + 2000, true);
        let finals: Vec<_> = out.iter().filter(|u| u.is_final).collect();
        assert_eq!(finals.len(), 1);
        assert!(finals[0].end_ms - finals[0].start_ms <= MAX_UTTERANCE_MS + 50);
        let rest = seg.finish().expect("speech went on after the cut");
        assert_eq!(rest.id, 2);
    }

    #[test]
    fn a_gap_moves_the_clock_on() {
        let mut seg = Segmenter::new(FRAME);
        feed(&mut seg, 1000, true);
        let closed = seg.skip(5000);
        assert_eq!(closed.len(), 1);
        feed(&mut seg, 1000, true);
        let later = seg.finish().unwrap();
        assert!(later.start_ms >= 6000, "{}", later.start_ms);
    }

    #[test]
    fn odd_chunk_sizes_give_the_same_result() {
        let mut whole = Segmenter::new(FRAME);
        let mut pieces = Segmenter::new(FRAME);
        let mut audio = vec![0.0; ms_to_samples(500)];
        audio.extend(vec![0.5; ms_to_samples(1000)]);
        audio.extend(vec![0.0; ms_to_samples(1000)]);
        let a = whole.push(&audio, |f| f[0] > 0.1);
        let mut b = Vec::new();
        for chunk in audio.chunks(333) {
            b.extend(pieces.push(chunk, |f| f[0] > 0.1));
        }
        assert_eq!(a, b);
    }
}
