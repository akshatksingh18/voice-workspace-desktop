//! Who said each "Others" utterance. A live diarizer listens to system audio
//! beside the transcriber and reports speaker turns a few seconds behind the
//! audio; each final utterance waits until the turns cover it, then takes the
//! speaker who talks most in it. Words show at once as "Others" and move to
//! "Speaker N" when their label arrives. No audio or text is kept here.

use serde::Serialize;

/// One speaker's stretch of audio, in ms on the source's clock.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Turn {
    pub speaker: i32,
    pub start_ms: i64,
    pub end_ms: i64,
}

/// What the diarizer has heard so far: its turns (the last may still be
/// open), how far its final output reaches, and whether it has finished.
#[derive(Debug, Default, Clone)]
pub struct Heard {
    pub turns: Vec<Turn>,
    pub covered_ms: i64,
    /// The stream is flushed (or failed): every turn is final.
    pub done: bool,
}

/// The speaker who talks most between `start_ms` and `end_ms`, if anyone
/// does; ties go to the lower id.
pub fn speaker_at(turns: &[Turn], start_ms: i64, end_ms: i64) -> Option<i32> {
    let mut heard: Vec<(i32, i64)> = Vec::new();
    for turn in turns {
        let overlap = turn.end_ms.min(end_ms) - turn.start_ms.max(start_ms);
        if overlap <= 0 {
            continue;
        }
        match heard
            .iter_mut()
            .find(|(speaker, _)| *speaker == turn.speaker)
        {
            Some((_, total)) => *total += overlap,
            None => heard.push((turn.speaker, overlap)),
        }
    }
    heard
        .into_iter()
        .max_by_key(|&(speaker, total)| (total, -speaker))
        .map(|(speaker, _)| speaker)
}

/// The meeting speaker key for a diarizer speaker id ("speaker-2").
pub fn speaker_key(speaker: i32) -> String {
    format!("speaker-{speaker}")
}

/// Final "Others" utterances waiting for their speaker.
#[derive(Debug, Default)]
pub struct Waiting {
    utterances: Vec<(u64, u64, u64)>,
}

impl Waiting {
    /// A final utterance with words, to label once the turns cover it.
    pub fn add(&mut self, id: u64, start_ms: u64, end_ms: u64) {
        self.utterances.push((id, start_ms, end_ms));
    }

    pub fn is_empty(&self) -> bool {
        self.utterances.is_empty()
    }

    /// The utterances the turns now cover, each with its speaker key. One
    /// that no turn overlaps stays "Others" and stops waiting.
    pub fn label(&mut self, heard: &Heard) -> Vec<(u64, String)> {
        let mut labelled = Vec::new();
        self.utterances.retain(|&(id, start_ms, end_ms)| {
            if !heard.done && end_ms as i64 > heard.covered_ms {
                return true;
            }
            if let Some(speaker) = speaker_at(&heard.turns, start_ms as i64, end_ms as i64) {
                labelled.push((id, speaker_key(speaker)));
            }
            false
        });
        labelled
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turn(speaker: i32, start_ms: i64, end_ms: i64) -> Turn {
        Turn {
            speaker,
            start_ms,
            end_ms,
        }
    }

    #[test]
    fn an_utterance_goes_to_whoever_talks_most_in_it() {
        let turns = vec![
            turn(1, 0, 2_000),
            turn(2, 1_800, 5_000),
            turn(1, 5_200, 6_000),
        ];
        assert_eq!(speaker_at(&turns, 0, 1_900), Some(1));
        assert_eq!(speaker_at(&turns, 1_500, 4_000), Some(2));
        assert_eq!(
            speaker_at(&turns, 4_600, 6_000),
            Some(1),
            "800 ms beats 400 ms"
        );
        assert_eq!(speaker_at(&turns, 7_000, 8_000), None);
        assert_eq!(
            speaker_at(&turns, 1_800, 2_000),
            Some(1),
            "a tie goes to the lower id"
        );
        assert_eq!(speaker_key(2), "speaker-2");
    }

    #[test]
    fn utterances_wait_until_the_turns_cover_them() {
        let mut waiting = Waiting::default();
        waiting.add(1, 0, 1_500);
        waiting.add(2, 2_000, 4_000);
        waiting.add(3, 9_000, 9_500);
        let mut heard = Heard {
            turns: vec![turn(1, 100, 1_400), turn(2, 2_100, 3_900)],
            covered_ms: 3_000,
            done: false,
        };
        assert_eq!(waiting.label(&heard), vec![(1, "speaker-1".to_string())]);
        heard.covered_ms = 10_000;
        assert_eq!(
            waiting.label(&heard),
            vec![(2, "speaker-2".to_string())],
            "utterance 3 has no turn, so it stays Others"
        );
        assert!(waiting.is_empty());
    }

    #[test]
    fn a_finished_diarizer_labels_everything_left() {
        let mut waiting = Waiting::default();
        waiting.add(4, 20_000, 21_000);
        let heard = Heard {
            turns: vec![turn(3, 19_900, 21_000)],
            covered_ms: 15_000,
            done: true,
        };
        assert_eq!(waiting.label(&heard), vec![(4, "speaker-3".to_string())]);
    }
}
