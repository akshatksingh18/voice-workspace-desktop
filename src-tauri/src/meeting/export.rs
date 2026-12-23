//! A finished meeting as a file: Markdown to read, or SubRip subtitles
//! (`.srt`) to show beside a recording of the call.

use super::blocks::{default_name, timestamp, Block};
use std::collections::HashMap;

/// A subtitle longer than this is cut at a word.
const MAX_CUE_CHARS: usize = 84;

fn name_of(block: &Block, names: &HashMap<String, String>) -> String {
    names
        .get(&block.speaker_key)
        .cloned()
        .unwrap_or_else(|| default_name(&block.speaker_key))
}

/// The title, when it was (already local time), its tags and the user's own
/// notes if there are any, and each block with its speaker, time and a star if
/// it is marked.
pub fn markdown(
    title: &str,
    when: &str,
    tags: &[String],
    own_notes: &str,
    blocks: &[Block],
    names: &HashMap<String, String>,
    marks: &[u64],
) -> String {
    let mut out = format!("# {}\n\n{when}\n", title.trim());
    if !tags.is_empty() {
        out.push_str(&format!("\nTags: {}\n", tags.join(", ")));
    }
    if !own_notes.is_empty() {
        out.push_str(&format!("\n## Notes\n\n{own_notes}\n\n## Transcript\n"));
    }
    for block in blocks.iter().filter(|block| !block.text.is_empty()) {
        out.push_str(&format!(
            "\n**{}** {}{}\n\n{}\n",
            name_of(block, names),
            timestamp(block.start_ms),
            if marks.contains(&block.id) {
                " \u{2605}"
            } else {
                ""
            },
            block.text
        ));
    }
    out
}

/// Subtitles: each block cut into short cues that share its time by length.
pub fn srt(blocks: &[Block], names: &HashMap<String, String>) -> String {
    let mut out = String::new();
    let mut number = 0;
    for block in blocks {
        let cues = cues(&block.text);
        let total: usize = cues.iter().map(|cue| cue.chars().count()).sum();
        let length = block.end_ms.saturating_sub(block.start_ms).max(1);
        let at = |chars: usize| block.start_ms + length * chars as u64 / total.max(1) as u64;
        let mut said = 0;
        for (index, cue) in cues.iter().enumerate() {
            number += 1;
            let start = at(said);
            said += cue.chars().count();
            // The speaker is named where a turn starts.
            let speaker = if index == 0 {
                format!("{}: ", name_of(block, names))
            } else {
                String::new()
            };
            out.push_str(&format!(
                "{number}\n{} --> {}\n{speaker}{cue}\n\n",
                srt_time(start),
                srt_time(at(said)),
            ));
        }
    }
    out
}

/// Text in pieces of whole words, ending a piece early at a sentence's end.
fn cues(text: &str) -> Vec<String> {
    let mut cues: Vec<String> = Vec::new();
    let mut cue = String::new();
    for word in text.split_whitespace() {
        let ends_sentence =
            cue.ends_with(['.', '?', '!']) && cue.chars().count() * 2 > MAX_CUE_CHARS;
        let too_long = cue.chars().count() + 1 + word.chars().count() > MAX_CUE_CHARS;
        if !cue.is_empty() && (ends_sentence || too_long) {
            cues.push(std::mem::take(&mut cue));
        }
        if !cue.is_empty() {
            cue.push(' ');
        }
        cue.push_str(word);
    }
    if !cue.is_empty() {
        cues.push(cue);
    }
    cues
}

fn srt_time(ms: u64) -> String {
    let seconds = ms / 1000;
    format!(
        "{:02}:{:02}:{:02},{:03}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60,
        ms % 1000
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meeting::blocks::Source;

    fn block(id: u64, speaker: &str, text: &str, start_ms: u64, end_ms: u64) -> Block {
        Block {
            id,
            source: Source::System,
            speaker_key: speaker.to_string(),
            text: text.to_string(),
            start_ms,
            end_ms,
            is_final: true,
        }
    }

    fn names() -> HashMap<String, String> {
        HashMap::from([("speaker-1".to_string(), "Dana".to_string())])
    }

    #[test]
    fn markdown_names_each_turn() {
        let blocks = [
            block(1, "speaker-1", "The release is ready.", 4_000, 6_000),
            block(2, "you", "", 6_000, 6_500),
            block(3, "you", "Good. Ship it.", 3_661_000, 3_663_000),
        ];
        assert_eq!(
            markdown(
                "Release call",
                "March 14, 2026, 3:05 PM",
                &[],
                "",
                &blocks,
                &names(),
                &[3]
            ),
            "# Release call\n\nMarch 14, 2026, 3:05 PM\n\
             \n**Dana** [0:04]\n\nThe release is ready.\n\
             \n**You** [1:01:01] \u{2605}\n\nGood. Ship it.\n"
        );
        assert_eq!(
            markdown(
                "Call",
                "Today",
                &["Work".to_string(), "Q3".to_string()],
                "Ask about dates",
                &blocks[..1],
                &names(),
                &[]
            ),
            "# Call\n\nToday\n\nTags: Work, Q3\n\n## Notes\n\nAsk about dates\n\n## Transcript\n\
             \n**Dana** [0:04]\n\nThe release is ready.\n"
        );
    }

    #[test]
    fn a_short_turn_is_one_subtitle() {
        let blocks = [
            block(1, "speaker-1", "The release is ready.", 4_000, 6_250),
            block(2, "you", "Ship it.", 3_661_000, 3_662_000),
        ];
        assert_eq!(
            srt(&blocks, &names()),
            "1\n00:00:04,000 --> 00:00:06,250\nDana: The release is ready.\n\n\
             2\n01:01:01,000 --> 01:01:02,000\nYou: Ship it.\n\n"
        );
    }

    #[test]
    fn a_long_turn_becomes_short_subtitles_over_its_whole_time() {
        let text = "We tested it on two laptops this week and nothing broke. \
                    The billing page still shows the old logo in the footer, and it \
                    confuses people, so that has to be fixed before we tell anyone.";
        let pieces = cues(text);
        assert_eq!(pieces.join(" "), text);
        assert_eq!(
            pieces[0],
            "We tested it on two laptops this week and nothing broke."
        );
        assert!(pieces
            .iter()
            .all(|cue| cue.chars().count() <= MAX_CUE_CHARS));
        let out = srt(&[block(1, "others", text, 10_000, 40_000)], &names());
        assert!(out.starts_with("1\n00:00:10,000 --> "));
        assert!(out.contains("--> 00:00:40,000\n"));
        assert_eq!(out.matches("Others: ").count(), 1);
    }
}
