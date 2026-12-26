//! Someone speaking to this app over other sound in the room.
//!
//! The voice detector hears a video or people talking as speech too, so with
//! them around an utterance neither starts nor ends where the user does. Here a
//! second segmenter hears only what is clearly louder than the room was, beside
//! the one that hears everything. Measured in the lab's `performance.md`.

use crate::meeting::segmenter::{Segmenter, UtteranceAudio};
use std::collections::VecDeque;

/// Times count in detector frames of 32 ms (512 samples at 16 kHz).
const ROOM_FRAMES: usize = 94;
/// So much of the room has to be heard first.
const FEWEST_ROOM_FRAMES: usize = 15;
/// How loud the room is: almost all of it is quieter.
const ROOM_SHARE: f32 = 0.85;
/// A voice starts this far above the room, in dB, and goes on this far above.
const STARTS_DB: f32 = 6.0;
const GOES_ON_DB: f32 = 5.0;
const ONSET_FRAMES: usize = 3;
const END_FRAMES: usize = 22;
/// Longer than anyone speaks to the app: the room itself became louder.
const LONGEST_FRAMES: usize = 1_250;

/// So soon after its start, a voice that is louder still is the same one.
const ONE_VOICE_FRAMES: usize = 45;

/// How a frame compares with how loud the room was before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sound {
    Room,
    Louder,
    /// Louder even than what was taken for the voice: that was the room, which
    /// had become louder (a video that starts).
    LouderStill,
}

#[derive(Default)]
struct Louder {
    recent: VecDeque<f32>,
    /// How loud the room was when the voice started, and for how long it has
    /// gone on.
    voice: Option<(f32, usize)>,
    loud_run: usize,
    quiet_run: usize,
}

impl Louder {
    fn hears(&mut self, frame: &[f32]) -> Sound {
        let level = decibels(frame);
        let room = self.room();
        if self.recent.len() >= ROOM_FRAMES {
            self.recent.pop_front();
        }
        self.recent.push_back(level);
        let Some(room) = room else {
            return Sound::Room;
        };
        let stands_out = level > room + STARTS_DB;
        let Some((before, frames)) = &mut self.voice else {
            if self.starts(stands_out) {
                self.voice = Some((room, 0));
            }
            return if stands_out {
                Sound::Louder
            } else {
                Sound::Room
            };
        };
        let loud = level > *before + GOES_ON_DB;
        *frames += 1;
        let frames = *frames;
        self.quiet_run = if loud { 0 } else { self.quiet_run + 1 };
        if self.starts(stands_out && frames >= ONE_VOICE_FRAMES) {
            self.voice = Some((room, 0));
            self.quiet_run = 0;
            return Sound::LouderStill;
        }
        if self.quiet_run >= END_FRAMES || frames > LONGEST_FRAMES {
            self.voice = None;
            self.quiet_run = 0;
            self.loud_run = 0;
        }
        if loud {
            Sound::Louder
        } else {
            Sound::Room
        }
    }

    fn starts(&mut self, stands_out: bool) -> bool {
        self.loud_run = if stands_out { self.loud_run + 1 } else { 0 };
        let starts = self.loud_run >= ONSET_FRAMES;
        if starts {
            self.loud_run = 0;
        }
        starts
    }

    fn room(&self) -> Option<f32> {
        if self.recent.len() < FEWEST_ROOM_FRAMES {
            return None;
        }
        let mut levels: Vec<f32> = self.recent.iter().copied().collect();
        levels.sort_by(f32::total_cmp);
        let at = (levels.len() as f32 * ROOM_SHARE) as usize;
        levels.get(at.min(levels.len() - 1)).copied()
    }
}

fn decibels(frame: &[f32]) -> f32 {
    let mean = frame.iter().map(|s| s * s).sum::<f32>() / frame.len().max(1) as f32;
    // Below a very quiet room it makes no difference.
    10.0 * mean.max(1e-7).log10()
}

/// The two segmenters over one microphone.
pub struct NearVoice {
    all: Segmenter,
    near: Segmenter,
    louder: Louder,
}

/// What a chunk of sound brought.
#[derive(Default)]
pub struct Utterances {
    /// Of a voice louder than the room.
    pub near: Vec<UtteranceAudio>,
    /// Of any voice.
    pub all: Vec<UtteranceAudio>,
}

impl NearVoice {
    pub fn new(frame_samples: usize, provisional_every_ms: u64) -> Self {
        let segmenter =
            || Segmenter::new(frame_samples).with_provisional_every(provisional_every_ms);
        Self {
            all: segmenter(),
            near: segmenter(),
            louder: Louder::default(),
        }
    }

    pub fn push(&mut self, audio: &[f32], mut is_voice: impl FnMut(&[f32]) -> bool) -> Utterances {
        let louder = &mut self.louder;
        let mut frames: Vec<(Vec<f32>, Sound)> = Vec::new();
        let all = self.all.push(audio, |frame| {
            let voice = is_voice(frame);
            let sound = louder.hears(frame);
            frames.push((
                frame.to_vec(),
                if voice || sound == Sound::LouderStill {
                    sound
                } else {
                    Sound::Room
                },
            ));
            voice
        });
        let mut near = Vec::new();
        for (frame, sound) in frames {
            if sound == Sound::LouderStill {
                self.near.start_again();
            }
            near.extend(self.near.push(&frame, |_| sound != Sound::Room));
        }
        Utterances { near, all }
    }

    /// Whatever is being said is of no use, or a gap broke it off.
    pub fn skip(&mut self) {
        self.all.skip(0);
        self.near.skip(0);
    }

    /// The end of listening: what any voice was still saying.
    pub fn finish(&mut self) -> Option<UtteranceAudio> {
        self.all.finish()
    }
}

/// The same stretch of sound, heard by both: in a quiet room.
pub fn same_sound(one: &UtteranceAudio, other: &UtteranceAudio) -> bool {
    let (longer, shorter) = (
        one.samples.len().max(other.samples.len()),
        one.samples.len().min(other.samples.len()),
    );
    one.is_final == other.is_final
        && one.start_ms.abs_diff(other.start_ms) <= 100
        && (longer - shorter) * 10 <= longer
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: usize = 512;

    /// Sound that swings a little, as talk behind the user does.
    fn sound(ms: usize, level: f32) -> Vec<f32> {
        let swing = |at: usize| [0.8, 1.0, 0.9][at / 1_600 % 3];
        (0..ms * 16)
            .map(|at| level * swing(at) * if at % 2 == 0 { 1.0 } else { -1.0 })
            .collect()
    }

    /// Everything above the quietest sound counts as a voice.
    fn hear(voice: &mut NearVoice, ms: usize, level: f32) -> Utterances {
        voice.push(&sound(ms, level), |frame| decibels(frame) > -60.0)
    }

    #[test]
    fn a_louder_voice_is_cut_out_of_the_talk_behind_it() {
        let mut voice = NearVoice::new(FRAME, 60_000);
        assert!(hear(&mut voice, 4_000, 0.02).near.is_empty());
        assert!(hear(&mut voice, 2_000, 0.08).near.is_empty());
        let after = hear(&mut voice, 1_500, 0.02);
        assert!(after.all.is_empty(), "the talk goes on");
        let [said] = &after.near[..] else {
            panic!("{} utterances", after.near.len());
        };
        assert!(
            (3_600..=4_050).contains(&said.start_ms),
            "{}",
            said.start_ms
        );
        assert!((5_950..=6_300).contains(&said.end_ms), "{}", said.end_ms);
    }

    #[test]
    fn in_a_quiet_room_both_hear_the_same() {
        let mut voice = NearVoice::new(FRAME, 60_000);
        hear(&mut voice, 2_000, 0.0);
        hear(&mut voice, 2_000, 0.05);
        let after = hear(&mut voice, 1_500, 0.0);
        assert!(same_sound(&after.near[0], &after.all[0]));
    }

    #[test]
    fn talk_alone_is_no_near_voice() {
        let mut voice = NearVoice::new(FRAME, 1_900);
        let heard = hear(&mut voice, 12_000, 0.05);
        assert!(heard.near.is_empty() && !heard.all.is_empty());
    }

    #[test]
    fn a_voice_is_cut_out_of_talk_that_has_just_started() {
        let mut voice = NearVoice::new(FRAME, 60_000);
        hear(&mut voice, 1_000, 0.0);
        hear(&mut voice, 2_500, 0.02);
        hear(&mut voice, 2_000, 0.08);
        let after = hear(&mut voice, 1_500, 0.02);
        assert!(after.all.is_empty(), "the talk goes on");
        assert_eq!(after.near.len(), 1);
        let said = &after.near[0];
        assert!(
            (3_100..=3_550).contains(&said.start_ms),
            "{}",
            said.start_ms
        );
        assert!((5_450..=5_800).contains(&said.end_ms), "{}", said.end_ms);
    }

    #[test]
    fn a_room_that_becomes_louder_is_the_room_again() {
        let mut voice = NearVoice::new(FRAME, 60_000);
        hear(&mut voice, 3_000, 0.01);
        hear(&mut voice, 45_000, 0.05);
        assert!(hear(&mut voice, 5_000, 0.05).near.is_empty());
        hear(&mut voice, 1_500, 0.2);
        assert_eq!(hear(&mut voice, 1_500, 0.05).near.len(), 1);
    }
}
