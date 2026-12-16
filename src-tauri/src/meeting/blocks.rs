//! The live meeting transcript as blocks: one block per continuous speaker
//! turn, updated in place while words arrive.
//!
//! Each source's transcriber sends utterances, provisional while speech goes on
//! and final once its audio is done. An utterance joins the newest block when
//! the speaker is the same, the gap since that block's end is short and the
//! block is not too long; otherwise it starts a new block. A later version of an
//! utterance replaces its text wherever it sits, so the view and Copy always
//! read the current words and there is no separate "finalize, then show" step.
//!
//! Every change comes back as a [`BlockChange`] with a version that only goes
//! up, so the view can apply them by block id in any arrival order.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use specta::Type;

/// A pause from the same speaker longer than this starts a new block.
pub const SILENCE_GAP_MS: u64 = 2_000;
/// A block this long is closed and the speaker's next words start a new one.
pub const MAX_BLOCK_WORDS: usize = 500;

/// Where the audio came from: the microphone (the user) or the computer's
/// own output (everyone else on the call).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Mic,
    System,
}

impl Source {
    /// The speaker key before diarization: "you" for the microphone and
    /// "others" for system audio.
    pub fn default_speaker(self) -> &'static str {
        match self {
            Source::Mic => "you",
            Source::System => "others",
        }
    }
}

/// One stretch of speech from one source, as its transcriber has it now.
#[derive(Clone, Debug, PartialEq)]
pub struct Utterance {
    pub source: Source,
    /// Counts up per source; a later version of the same utterance reuses it.
    pub id: u64,
    /// "you", "others", or "speaker-N" once diarization splits system audio.
    pub speaker_key: String,
    pub text: String,
    /// Milliseconds on the session's one timebase.
    pub start_ms: u64,
    pub end_ms: u64,
    pub is_final: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
pub struct Block {
    pub id: u64,
    pub source: Source,
    pub speaker_key: String,
    pub text: String,
    pub start_ms: u64,
    pub end_ms: u64,
    /// No more words will arrive and none of its text is provisional.
    pub is_final: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BlockChange {
    /// The block is new or its text, times or state changed.
    Upsert { block: Block, version: u64 },
    /// Everything in the block turned out to be noise; remove it.
    Retract { id: u64, version: u64 },
}

#[derive(Debug)]
struct Part {
    source: Source,
    id: u64,
    text: String,
    start_ms: u64,
    end_ms: u64,
    is_final: bool,
}

#[derive(Debug)]
struct Entry {
    id: u64,
    source: Source,
    speaker_key: String,
    parts: Vec<Part>,
    closed: bool,
    retracted: bool,
}

impl Entry {
    fn block(&self) -> Block {
        let text = self
            .parts
            .iter()
            .map(|part| part.text.trim())
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        Block {
            id: self.id,
            source: self.source,
            speaker_key: self.speaker_key.clone(),
            text,
            start_ms: self.parts.iter().map(|p| p.start_ms).min().unwrap_or(0),
            end_ms: self.parts.iter().map(|p| p.end_ms).max().unwrap_or(0),
            is_final: self.closed && self.parts.iter().all(|p| p.is_final),
        }
    }

    fn words(&self) -> usize {
        self.parts
            .iter()
            .map(|part| part.text.split_whitespace().count())
            .sum()
    }
}

/// Turns utterances into blocks for one meeting.
#[derive(Debug, Default)]
pub struct BlockEngine {
    entries: Vec<Entry>,
    /// (source, utterance id) → index into `entries`.
    placed: HashMap<(Source, u64), usize>,
    next_id: u64,
    version: u64,
}

impl BlockEngine {
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes a new utterance or a later version of one and returns what changed.
    pub fn apply(&mut self, utterance: Utterance) -> Vec<BlockChange> {
        let key = (utterance.source, utterance.id);
        if let Some(&index) = self.placed.get(&key) {
            return self.update(index, utterance);
        }
        if utterance.text.trim().is_empty() {
            return Vec::new();
        }
        let mut changes = Vec::new();
        let index = match self.joinable(&utterance) {
            Some(index) => index,
            None => {
                changes.extend(self.close_open());
                self.next_id += 1;
                self.entries.push(Entry {
                    id: self.next_id,
                    source: utterance.source,
                    speaker_key: utterance.speaker_key.clone(),
                    parts: Vec::new(),
                    closed: false,
                    retracted: false,
                });
                self.entries.len() - 1
            }
        };
        self.entries[index].parts.push(Part {
            source: utterance.source,
            id: utterance.id,
            text: utterance.text,
            start_ms: utterance.start_ms,
            end_ms: utterance.end_ms,
            is_final: utterance.is_final,
        });
        self.placed.insert(key, index);
        changes.push(self.upsert(index));
        changes
    }

    /// Closes every block: on Stop, once the transcribers have sent their final
    /// text. Returns the blocks that became final.
    pub fn stop(&mut self) -> Vec<BlockChange> {
        let open: Vec<usize> = (0..self.entries.len())
            .filter(|&i| !self.entries[i].closed && !self.entries[i].retracted)
            .collect();
        open.into_iter()
            .map(|index| {
                self.entries[index].closed = true;
                self.upsert(index)
            })
            .collect()
    }

    /// The blocks in order, without retracted ones.
    pub fn blocks(&self) -> Vec<Block> {
        self.entries
            .iter()
            .filter(|entry| !entry.retracted)
            .map(Entry::block)
            .collect()
    }

    fn update(&mut self, index: usize, utterance: Utterance) -> Vec<BlockChange> {
        let entry = &mut self.entries[index];
        let Some(part) = entry
            .parts
            .iter_mut()
            .find(|p| p.source == utterance.source && p.id == utterance.id)
        else {
            return Vec::new();
        };
        if part.is_final {
            // A final utterance is never changed by a late provisional version.
            return Vec::new();
        }
        part.text = utterance.text;
        part.start_ms = utterance.start_ms;
        part.end_ms = utterance.end_ms;
        part.is_final = utterance.is_final;
        if part.is_final && part.text.trim().is_empty() {
            entry
                .parts
                .retain(|p| !(p.source == utterance.source && p.id == utterance.id));
            self.placed.remove(&(utterance.source, utterance.id));
            if entry.parts.is_empty() {
                entry.retracted = true;
                self.version += 1;
                return vec![BlockChange::Retract {
                    id: entry.id,
                    version: self.version,
                }];
            }
        }
        vec![self.upsert(index)]
    }

    /// The newest block, if this utterance continues it.
    fn joinable(&self, utterance: &Utterance) -> Option<usize> {
        let index = self.entries.iter().rposition(|e| !e.retracted)?;
        let entry = &self.entries[index];
        let block = entry.block();
        let continues = !entry.closed
            && entry.source == utterance.source
            && entry.speaker_key == utterance.speaker_key
            && utterance.start_ms <= block.end_ms + SILENCE_GAP_MS
            && entry.words() < MAX_BLOCK_WORDS;
        continues.then_some(index)
    }

    /// Closes the open blocks before a new one starts; returns those whose
    /// state changed to final.
    fn close_open(&mut self) -> Vec<BlockChange> {
        let mut changes = Vec::new();
        for index in 0..self.entries.len() {
            let entry = &mut self.entries[index];
            if entry.closed || entry.retracted {
                continue;
            }
            entry.closed = true;
            if entry.parts.iter().all(|p| p.is_final) {
                changes.push(self.upsert(index));
            }
        }
        changes
    }

    fn upsert(&mut self, index: usize) -> BlockChange {
        self.version += 1;
        BlockChange::Upsert {
            block: self.entries[index].block(),
            version: self.version,
        }
    }
}

/// The name shown for a speaker key when the user has not named it.
pub fn default_name(speaker_key: &str) -> String {
    match speaker_key {
        "you" => "You".to_string(),
        "others" => "Others".to_string(),
        key => match key.strip_prefix("speaker-") {
            Some(n) => format!("Speaker {n}"),
            None => "Unknown speaker".to_string(),
        },
    }
}

/// "[m:ss]" from the meeting start, "[h:mm:ss]" from an hour on.
pub fn timestamp(ms: u64) -> String {
    let seconds = ms / 1000;
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h > 0 {
        format!("[{h}:{m:02}:{s:02}]")
    } else {
        format!("[{m}:{s:02}]")
    }
}

/// The whole transcript as Copy puts it on the clipboard: every block in
/// order as `Name [time]:` and its text, blocks separated by a blank line.
pub fn transcript_text(blocks: &[Block], names: &HashMap<String, String>) -> String {
    blocks
        .iter()
        .filter(|block| !block.text.is_empty())
        .map(|block| {
            let name = names
                .get(&block.speaker_key)
                .cloned()
                .unwrap_or_else(|| default_name(&block.speaker_key));
            format!("{name} {}: {}", timestamp(block.start_ms), block.text)
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(source: Source, id: u64, text: &str, start: u64, end: u64, fin: bool) -> Utterance {
        Utterance {
            source,
            id,
            speaker_key: source.default_speaker().to_string(),
            text: text.to_string(),
            start_ms: start,
            end_ms: end,
            is_final: fin,
        }
    }

    fn texts(engine: &BlockEngine) -> Vec<(String, String, bool)> {
        engine
            .blocks()
            .into_iter()
            .map(|b| (b.speaker_key, b.text, b.is_final))
            .collect()
    }

    #[test]
    fn provisional_words_update_the_block_in_place() {
        let mut engine = BlockEngine::new();
        let first = engine.apply(said(Source::Mic, 1, "Let's start", 0, 800, false));
        let second = engine.apply(said(Source::Mic, 1, "Let's start with", 0, 1200, false));
        let (BlockChange::Upsert { block: a, .. }, BlockChange::Upsert { block: b, .. }) =
            (&first[0], &second[0])
        else {
            panic!("expected upserts");
        };
        assert_eq!(a.id, b.id);
        assert_eq!(b.text, "Let's start with");
        assert!(!b.is_final);
    }

    #[test]
    fn the_same_speaker_after_a_short_pause_continues_the_block() {
        let mut engine = BlockEngine::new();
        engine.apply(said(Source::Mic, 1, "First point.", 0, 1000, true));
        engine.apply(said(Source::Mic, 2, "Second point.", 2500, 3500, true));
        assert_eq!(
            texts(&engine),
            vec![("you".into(), "First point. Second point.".into(), false)]
        );
    }

    #[test]
    fn a_long_pause_or_another_source_starts_a_new_block() {
        let mut engine = BlockEngine::new();
        engine.apply(said(Source::Mic, 1, "Hello.", 0, 1000, true));
        engine.apply(said(Source::Mic, 2, "Anyone there?", 3500, 4500, true));
        engine.apply(said(Source::System, 1, "Yes, I'm here.", 5000, 6000, true));
        assert_eq!(
            texts(&engine),
            vec![
                ("you".into(), "Hello.".into(), true),
                ("you".into(), "Anyone there?".into(), true),
                ("others".into(), "Yes, I'm here.".into(), false),
            ]
        );
    }

    #[test]
    fn a_provisional_utterance_in_a_closed_block_still_updates_it() {
        let mut engine = BlockEngine::new();
        engine.apply(said(Source::Mic, 1, "I think", 0, 900, false));
        engine.apply(said(Source::System, 1, "Sorry,", 500, 900, false));
        let changes = engine.apply(said(Source::Mic, 1, "I think we should", 0, 1400, true));
        let BlockChange::Upsert { block, .. } = &changes[0] else {
            panic!("expected an upsert");
        };
        assert_eq!(block.text, "I think we should");
        assert!(block.is_final, "closed and all final");
    }

    #[test]
    fn noise_that_finalizes_empty_is_retracted() {
        let mut engine = BlockEngine::new();
        engine.apply(said(Source::System, 1, "uh", 0, 300, false));
        let changes = engine.apply(said(Source::System, 1, "", 0, 300, true));
        assert!(matches!(changes[0], BlockChange::Retract { id: 1, .. }));
        assert!(engine.blocks().is_empty());
        engine.apply(said(Source::System, 2, "Okay.", 400, 900, true));
        assert_eq!(engine.blocks()[0].id, 2, "a retracted block is not reused");
    }

    #[test]
    fn a_final_utterance_ignores_a_late_provisional_version() {
        let mut engine = BlockEngine::new();
        engine.apply(said(Source::Mic, 1, "Ship it Friday.", 0, 1000, true));
        assert!(engine
            .apply(said(Source::Mic, 1, "Ship it", 0, 700, false))
            .is_empty());
        assert_eq!(engine.blocks()[0].text, "Ship it Friday.");
    }

    #[test]
    fn a_full_block_starts_a_new_one() {
        let mut engine = BlockEngine::new();
        let long = vec!["word"; MAX_BLOCK_WORDS].join(" ");
        engine.apply(said(Source::Mic, 1, &long, 0, 1000, true));
        engine.apply(said(Source::Mic, 2, "More.", 1200, 1500, true));
        assert_eq!(engine.blocks().len(), 2);
    }

    #[test]
    fn versions_only_go_up_and_stop_finalizes_open_blocks() {
        let mut engine = BlockEngine::new();
        let mut versions = Vec::new();
        let mut record = |changes: Vec<BlockChange>| {
            for change in changes {
                versions.push(match change {
                    BlockChange::Upsert { version, .. } | BlockChange::Retract { version, .. } => {
                        version
                    }
                });
            }
        };
        record(engine.apply(said(Source::Mic, 1, "One.", 0, 500, true)));
        record(engine.apply(said(Source::System, 1, "Two.", 600, 900, true)));
        let stopped = engine.stop();
        assert_eq!(stopped.len(), 1);
        record(stopped);
        assert!(versions.windows(2).all(|w| w[0] < w[1]));
        assert!(engine.blocks().iter().all(|b| b.is_final));
    }

    #[test]
    fn copy_writes_names_and_times() {
        let blocks = vec![
            Block {
                id: 1,
                source: Source::Mic,
                speaker_key: "you".into(),
                text: "Can you hear me?".into(),
                start_ms: 4_000,
                end_ms: 5_000,
                is_final: true,
            },
            Block {
                id: 2,
                source: Source::System,
                speaker_key: "speaker-2".into(),
                text: "Yes.".into(),
                start_ms: 3_725_000,
                end_ms: 3_726_000,
                is_final: false,
            },
        ];
        let mut names = HashMap::new();
        names.insert("you".to_string(), "Priya".to_string());
        assert_eq!(
            transcript_text(&blocks, &names),
            "Priya [0:04]: Can you hear me?\n\nSpeaker 2 [1:02:05]: Yes."
        );
        assert_eq!(default_name("others"), "Others");
        assert_eq!(default_name("x"), "Unknown speaker");
    }
}
