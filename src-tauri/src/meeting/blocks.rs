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
//!
//! A microphone utterance that repeats what system audio said at the same
//! time is the call heard through the speakers ([`echo`]): it is held back,
//! or taken out of its block when the call's words arrive after it.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use specta::Type;

use super::echo;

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
        match utterance.source {
            Source::Mic => {
                // A later version that is no longer echo is placed as new.
                if self.is_echo(&utterance, None) {
                    return self.remove_part(key, true);
                }
            }
            Source::System => {
                let (start, end) = (utterance.start_ms, utterance.end_ms);
                if let Some(&index) = self.placed.get(&key) {
                    let mut changes = self.update(index, utterance);
                    changes.extend(self.drop_echoes(start, end, None));
                    return changes;
                }
                // Echo goes first, so the call's words can join the block
                // the echo had closed.
                let mut changes = self.drop_echoes(start, end, Some(&utterance));
                changes.extend(self.place(utterance));
                return changes;
            }
        }
        if let Some(&index) = self.placed.get(&key) {
            return self.update(index, utterance);
        }
        self.place(utterance)
    }

    /// Puts a new utterance into the newest block or a new one.
    fn place(&mut self, utterance: Utterance) -> Vec<BlockChange> {
        let key = (utterance.source, utterance.id);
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

    /// Gives one utterance its speaker once diarization knows it. The
    /// utterance leaves its block, which splits around it when other words
    /// share it, and joins the block before it when that is the same speaker
    /// and close enough; otherwise it becomes a block of its own. Block ids
    /// already sent keep their place. Returns what changed.
    pub fn relabel(
        &mut self,
        source: Source,
        utterance: u64,
        speaker_key: &str,
    ) -> Vec<BlockChange> {
        let Some(&index) = self.placed.get(&(source, utterance)) else {
            return Vec::new();
        };
        if self.entries[index].speaker_key == speaker_key {
            return Vec::new();
        }
        let entry = &mut self.entries[index];
        let Some(position) = entry
            .parts
            .iter()
            .position(|p| p.source == source && p.id == utterance)
        else {
            return Vec::new();
        };
        let old_key = entry.speaker_key.clone();
        let closed = entry.closed;
        let after = entry.parts.split_off(position + 1);
        let part = entry.parts.pop().expect("the part is at `position`");
        let before = std::mem::take(&mut entry.parts);

        let mut changes = Vec::new();
        // (speaker key, parts, closed) for the blocks that replace this one.
        let mut pieces: Vec<(String, Vec<Part>, bool)> = Vec::new();
        let mut part = Some(part);
        if before.is_empty() {
            let joins = part
                .as_ref()
                .and_then(|p| self.joinable_before(index, p, speaker_key));
            if let (Some(previous), Some(moved)) = (joins, joins.and_then(|_| part.take())) {
                self.entries[previous].parts.push(moved);
                changes.push(self.upsert(previous));
            }
        } else {
            pieces.push((old_key.clone(), before, true));
        }
        if let Some(part) = part {
            pieces.push((
                speaker_key.to_string(),
                vec![part],
                closed || !after.is_empty(),
            ));
        }
        if !after.is_empty() {
            pieces.push((old_key, after, closed));
        }

        let mut pieces = pieces.into_iter();
        match pieces.next() {
            Some((key, parts, closed)) => {
                let entry = &mut self.entries[index];
                entry.speaker_key = key;
                entry.parts = parts;
                entry.closed = closed;
                changes.push(self.upsert(index));
            }
            None => {
                self.entries[index].retracted = true;
                self.version += 1;
                changes.push(BlockChange::Retract {
                    id: self.entries[index].id,
                    version: self.version,
                });
            }
        }
        for (offset, (key, parts, closed)) in pieces.enumerate() {
            self.next_id += 1;
            let at = index + 1 + offset;
            self.entries.insert(
                at,
                Entry {
                    id: self.next_id,
                    source,
                    speaker_key: key,
                    parts,
                    closed,
                    retracted: false,
                },
            );
            changes.push(self.upsert(at));
        }
        self.placed = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| !entry.retracted)
            .flat_map(|(i, entry)| entry.parts.iter().map(move |p| ((p.source, p.id), i)))
            .collect();
        changes
    }

    /// The block just before `index` if `part`, now spoken by `speaker_key`,
    /// continues it.
    fn joinable_before(&self, index: usize, part: &Part, speaker_key: &str) -> Option<usize> {
        let previous = self.entries[..index].iter().rposition(|e| !e.retracted)?;
        let entry = &self.entries[previous];
        let continues = entry.source == part.source
            && entry.speaker_key == speaker_key
            && part.start_ms <= entry.block().end_ms + SILENCE_GAP_MS
            && entry.words() < MAX_BLOCK_WORDS;
        continues.then_some(previous)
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
            return self.remove_part((utterance.source, utterance.id), false);
        }
        vec![self.upsert(index)]
    }

    /// Takes one utterance out of its block, retracting the block when it
    /// held nothing else. For an echo, the block the echo had closed opens
    /// again, so the call's next words can join it.
    fn remove_part(&mut self, key: (Source, u64), echo: bool) -> Vec<BlockChange> {
        let Some(index) = self.placed.remove(&key) else {
            return Vec::new();
        };
        let entry = &mut self.entries[index];
        entry.parts.retain(|p| (p.source, p.id) != key);
        if !entry.parts.is_empty() {
            return vec![self.upsert(index)];
        }
        entry.retracted = true;
        self.version += 1;
        let mut changes = vec![BlockChange::Retract {
            id: entry.id,
            version: self.version,
        }];
        let newest = !self.entries[index + 1..].iter().any(|e| !e.retracted);
        if echo && newest {
            if let Some(previous) = self.entries[..index].iter().rposition(|e| !e.retracted) {
                if self.entries[previous].closed {
                    self.entries[previous].closed = false;
                    changes.push(self.upsert(previous));
                }
            }
        }
        changes
    }

    /// Whether a microphone utterance repeats system audio from the same
    /// time; `arriving` is a system utterance not yet in a block.
    fn is_echo(&self, mic: &Utterance, arriving: Option<&Utterance>) -> bool {
        let said = echo::words(&mic.text);
        if said.is_empty() {
            return false;
        }
        let mut heard: Vec<(u64, &str)> = self
            .entries
            .iter()
            .filter(|e| !e.retracted && e.source == Source::System)
            .flat_map(|e| e.parts.iter())
            .filter(|p| echo::near(p.start_ms, p.end_ms, mic.start_ms, mic.end_ms))
            .map(|p| (p.start_ms, p.text.as_str()))
            .collect();
        if let Some(u) =
            arriving.filter(|u| echo::near(u.start_ms, u.end_ms, mic.start_ms, mic.end_ms))
        {
            heard.push((u.start_ms, u.text.as_str()));
        }
        heard.sort_by_key(|(start, _)| *start);
        let heard: Vec<String> = heard
            .into_iter()
            .flat_map(|(_, text)| echo::words(text))
            .collect();
        echo::repeats(&said, &heard)
    }

    /// Takes out the microphone utterances near this system audio that now
    /// turn out to repeat it.
    fn drop_echoes(
        &mut self,
        start_ms: u64,
        end_ms: u64,
        arriving: Option<&Utterance>,
    ) -> Vec<BlockChange> {
        let candidates: Vec<Utterance> = self
            .entries
            .iter()
            .filter(|e| !e.retracted)
            .flat_map(|e| e.parts.iter())
            .filter(|p| {
                p.source == Source::Mic && echo::near(p.start_ms, p.end_ms, start_ms, end_ms)
            })
            .map(|p| Utterance {
                source: Source::Mic,
                id: p.id,
                speaker_key: String::new(),
                text: p.text.clone(),
                start_ms: p.start_ms,
                end_ms: p.end_ms,
                is_final: p.is_final,
            })
            .collect();
        let mut changes = Vec::new();
        for mic in candidates {
            if self.is_echo(&mic, arriving) {
                changes.extend(self.remove_part((Source::Mic, mic.id), true));
            }
        }
        changes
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

    fn others(engine: &mut BlockEngine, id: u64, text: &str, start: u64, end: u64) {
        engine.apply(said(Source::System, id, text, start, end, true));
    }

    #[test]
    fn diarization_splits_others_into_speakers_as_labels_arrive() {
        let mut engine = BlockEngine::new();
        others(&mut engine, 1, "Hi all.", 0, 800);
        others(&mut engine, 2, "Hello.", 1_200, 1_800);
        others(&mut engine, 3, "Shall we start?", 2_200, 3_000);
        others(&mut engine, 4, "Yes.", 3_400, 3_800);
        assert_eq!(
            engine.blocks().len(),
            1,
            "one Others block before any label"
        );

        let first = engine.relabel(Source::System, 1, "speaker-1");
        assert!(matches!(&first[0], BlockChange::Upsert { block, .. } if block.id == 1));
        engine.relabel(Source::System, 2, "speaker-2");
        engine.relabel(Source::System, 3, "speaker-1");
        engine.relabel(Source::System, 4, "speaker-2");
        assert_eq!(
            texts(&engine)
                .into_iter()
                .map(|(key, text, _)| (key, text))
                .collect::<Vec<_>>(),
            vec![
                ("speaker-1".into(), "Hi all.".into()),
                ("speaker-2".into(), "Hello.".into()),
                ("speaker-1".into(), "Shall we start?".into()),
                ("speaker-2".into(), "Yes.".into()),
            ]
        );
        assert_eq!(engine.blocks()[0].id, 1, "the first block keeps its id");
    }

    #[test]
    fn the_same_speaker_merges_back_into_one_block() {
        let mut engine = BlockEngine::new();
        others(&mut engine, 1, "First.", 0, 800);
        others(&mut engine, 2, "Second.", 1_000, 1_800);
        engine.relabel(Source::System, 1, "speaker-1");
        let changes = engine.relabel(Source::System, 2, "speaker-1");
        assert!(
            changes
                .iter()
                .any(|c| matches!(c, BlockChange::Retract { .. })),
            "the emptied block is retracted"
        );
        assert_eq!(
            texts(&engine),
            vec![("speaker-1".into(), "First. Second.".into(), true)]
        );
        // Words that arrive later, still unlabelled, start an Others block.
        others(&mut engine, 3, "Third.", 2_000, 2_500);
        assert_eq!(engine.blocks().len(), 2);
        assert!(engine.relabel(Source::System, 1, "speaker-1").is_empty());
    }

    #[test]
    fn a_label_in_the_middle_splits_the_block_and_later_versions_still_land() {
        let mut engine = BlockEngine::new();
        others(&mut engine, 1, "One.", 0, 500);
        engine.apply(said(Source::System, 2, "Two", 700, 1_000, false));
        others(&mut engine, 3, "Three.", 1_200, 1_500);
        engine.relabel(Source::System, 2, "speaker-3");
        let keys: Vec<String> = engine.blocks().into_iter().map(|b| b.speaker_key).collect();
        assert_eq!(keys, vec!["others", "speaker-3", "others"]);
        engine.apply(said(Source::System, 2, "Two, then.", 700, 1_100, true));
        assert_eq!(engine.blocks()[1].text, "Two, then.");
        let ids: Vec<u64> = engine.blocks().into_iter().map(|b| b.id).collect();
        let mut unique = ids.clone();
        unique.dedup();
        assert_eq!(ids, unique, "every block has its own id");
    }

    fn mic(
        engine: &mut BlockEngine,
        id: u64,
        text: &str,
        start: u64,
        end: u64,
        fin: bool,
    ) -> Vec<BlockChange> {
        engine.apply(said(Source::Mic, id, text, start, end, fin))
    }

    #[test]
    fn echo_of_the_call_after_its_words_is_never_shown() {
        let mut engine = BlockEngine::new();
        others(&mut engine, 1, "We can ship the build on Friday.", 0, 2_500);
        let changes = mic(
            &mut engine,
            1,
            "We can ship a build on Friday.",
            100,
            2_600,
            true,
        );
        assert!(changes.is_empty());
        assert_eq!(
            texts(&engine),
            vec![(
                "others".into(),
                "We can ship the build on Friday.".into(),
                false
            )]
        );
    }

    #[test]
    fn echo_before_the_call_is_taken_out_and_the_call_continues_its_block() {
        let mut engine = BlockEngine::new();
        others(&mut engine, 1, "Let's begin.", 0, 1_000);
        mic(&mut engine, 1, "Hello everyone", 1_200, 2_400, false);
        assert_eq!(
            engine.blocks().len(),
            2,
            "the echo shows until the call's words come"
        );

        let changes = engine.apply(said(
            Source::System,
            2,
            "Hello everyone, welcome to the review.",
            1_100,
            3_000,
            true,
        ));
        assert!(changes
            .iter()
            .any(|c| matches!(c, BlockChange::Retract { id: 2, .. })));
        assert!(mic(
            &mut engine,
            1,
            "Hello everyone, welcome to the review.",
            1_200,
            3_100,
            true
        )
        .is_empty());
        assert_eq!(
            texts(&engine),
            vec![(
                "others".into(),
                "Let's begin. Hello everyone, welcome to the review.".into(),
                false
            )]
        );
    }

    #[test]
    fn the_calls_final_words_take_out_an_echo_its_provisional_words_missed() {
        let mut engine = BlockEngine::new();
        engine.apply(said(Source::System, 1, "We can", 0, 800, false));
        mic(
            &mut engine,
            1,
            "We can ship the build on Friday.",
            100,
            2_600,
            true,
        );
        assert_eq!(engine.blocks().len(), 2);
        engine.apply(said(
            Source::System,
            1,
            "We can ship the build on Friday.",
            0,
            2_500,
            true,
        ));
        assert_eq!(
            texts(&engine),
            vec![(
                "others".into(),
                "We can ship the build on Friday.".into(),
                false
            )]
        );
    }

    #[test]
    fn the_users_own_words_during_the_call_are_kept() {
        let mut engine = BlockEngine::new();
        others(
            &mut engine,
            1,
            "Thanks everyone, I think the build is ready and we should look at it tomorrow.",
            0,
            5_000,
        );
        mic(
            &mut engine,
            1,
            "I think we should ship it now.",
            2_000,
            4_000,
            true,
        );
        mic(&mut engine, 2, "Sounds good.", 5_200, 6_000, true);
        let keys: Vec<String> = engine.blocks().into_iter().map(|b| b.speaker_key).collect();
        assert_eq!(keys, vec!["others", "you"]);
        assert_eq!(
            engine.blocks()[1].text,
            "I think we should ship it now. Sounds good."
        );
    }

    #[test]
    fn the_same_words_said_later_are_not_echo() {
        let mut engine = BlockEngine::new();
        others(&mut engine, 1, "Ship it Friday.", 0, 1_000);
        mic(&mut engine, 1, "Ship it Friday.", 10_000, 11_000, true);
        assert_eq!(engine.blocks().len(), 2);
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
