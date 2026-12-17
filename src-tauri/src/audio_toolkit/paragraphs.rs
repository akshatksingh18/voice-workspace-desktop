//! Paragraphs for the Structured cleanup level: a long dictation is split
//! into paragraphs where the speaker plainly moves to a new point ("Also, …",
//! "Moving on, …", "One more thing, …"). Only line breaks are added; no word
//! is added, dropped or changed, so the meaning checks have nothing to catch.
//!
//! Text that is already laid out (a line break, a list, an email) and short
//! dictation stay as they are, as does a cue in a paragraph's first two
//! sentences, so a paragraph never ends after one sentence.

/// Dictation shorter than this stays one paragraph.
const MIN_WORDS: usize = 60;
/// Sentences a paragraph has before a cue may start the next one.
const MIN_SENTENCES: usize = 2;

/// Sentence openers that start a new point. Matched case-insensitively at the
/// start of a sentence, as whole words.
const CUES: &[&str] = &[
    "also",
    "additionally",
    "in addition",
    "another thing",
    "one more thing",
    "next",
    "separately",
    "on another note",
    "on a different note",
    "on a separate note",
    "moving on",
    "anyway",
    "anyways",
    "besides that",
    "apart from that",
    "other than that",
    "finally",
    "lastly",
    "as for",
    "regarding",
    "meanwhile",
];

/// Sentences of one line, each keeping its end mark and the space after it.
fn sentences(text: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut start = 0;
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    for (i, &(_, c)) in chars.iter().enumerate() {
        // An end mark, a space, then a capital letter: a sentence boundary.
        let space = chars.get(i + 1).is_some_and(|&(_, next)| next == ' ');
        let capital = chars.get(i + 2).filter(|&&(_, next)| next.is_uppercase());
        if let (true, true, Some(&(end, _))) = (matches!(c, '.' | '?' | '!'), space, capital) {
            found.push(&text[start..end]);
            start = end;
        }
    }
    if start < text.len() {
        found.push(&text[start..]);
    }
    found
}

fn starts_with_cue(sentence: &str) -> bool {
    let lower = sentence.trim_start().to_lowercase();
    CUES.iter().any(|cue| {
        lower.strip_prefix(cue).is_some_and(|rest| {
            rest.chars()
                .next()
                .is_none_or(|next| !next.is_alphanumeric() && next != '\'' && next != '’')
        })
    })
}

/// `text` with a blank line before each sentence that starts a new point.
pub fn lay_out_paragraphs(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.contains('\n') || trimmed.split_whitespace().count() < MIN_WORDS {
        return text.to_string();
    }
    let parts = sentences(trimmed);
    let mut out = String::with_capacity(trimmed.len() + 8);
    let mut in_paragraph = 0;
    let mut breaks = 0;
    for sentence in parts {
        if in_paragraph >= MIN_SENTENCES && starts_with_cue(sentence) {
            let kept = out.trim_end().len();
            out.truncate(kept);
            out.push_str("\n\n");
            in_paragraph = 0;
            breaks += 1;
        }
        out.push_str(sentence);
        in_paragraph += 1;
    }
    if breaks == 0 {
        return text.to_string();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONG: &str = "Thanks for the update on the launch plan. The design review went \
        well and the team agreed on the new layout for the settings page. We still need the \
        final icons from the designer before Friday. Also, the budget for the next quarter \
        needs a second look because the cloud costs went up last month. Can you send me the \
        numbers by Thursday? Moving on, the hiring plan is on track and we have two \
        interviews next week.";

    #[test]
    fn a_long_dictation_breaks_where_a_new_point_starts() {
        let laid = lay_out_paragraphs(LONG);
        let paragraphs: Vec<&str> = laid.split("\n\n").collect();
        assert_eq!(paragraphs.len(), 3, "{laid}");
        assert!(paragraphs[1].starts_with("Also, the budget"));
        assert!(paragraphs[2].starts_with("Moving on, the hiring"));
        // Only line breaks were added.
        assert_eq!(
            laid.split_whitespace().collect::<Vec<_>>(),
            LONG.split_whitespace().collect::<Vec<_>>()
        );
    }

    #[test]
    fn short_or_laid_out_text_is_left_alone() {
        let short = "Thanks. Also, send the file. Next, call Sam.";
        assert_eq!(lay_out_paragraphs(short), short);
        let laid = LONG.replacen("Also,", "\nAlso,", 1);
        assert_eq!(lay_out_paragraphs(&laid), laid);
    }

    #[test]
    fn a_cue_too_early_or_inside_a_word_is_not_a_break() {
        // "Also" in the second sentence would leave one sentence alone.
        let early = LONG.replacen("The design review", "Also, the design review", 1);
        let laid = lay_out_paragraphs(&early);
        assert!(!laid.contains("\n\nAlso, the design"), "{laid}");
        // "Nextcloud" and "Next's" are not the cue "next".
        assert!(!starts_with_cue("Nextcloud is down."));
        assert!(starts_with_cue("Next, we ship."));
        assert!(starts_with_cue("as for the budget, it is fine."));
    }

    #[test]
    fn decimals_and_abbreviations_do_not_split_sentences() {
        assert_eq!(sentences("It costs 3.5 dollars. Also, e.g. this.").len(), 2);
    }
}
