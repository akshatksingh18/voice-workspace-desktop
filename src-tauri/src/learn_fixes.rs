//! Learns names from the user's fixes to a dictation in other apps: "readies"
//! corrected to "Redis" offers "Redis" as a Custom Word on the Dictionary page.
//!
//! Opt-in. After a paste, the box it went into is read again once a second for
//! up to two minutes, on this computer only (`cursor_text.rs` owns which boxes
//! and apps are never read). Only changes inside the pasted words count. The
//! box's text is dropped after each look and never logged or saved; what stays
//! is the corrected word and the words it replaced, until the user answers.
//! Nothing becomes a Custom Word without a click.

use crate::audio_toolkit::text::is_common_word;
use crate::settings::{AppSettings, SuggestedWord};
use std::ops::Range;

/// A fix longer than this is a rewrite, not a mishearing.
const MAX_HEARD_WORDS: usize = 4;
const MAX_NAME_WORDS: usize = 2;
const MIN_NAME_CHARS: usize = 3;
/// As the Dictionary page's box allows.
const MAX_NAME_CHARS: usize = 50;
/// Below this a fix is a change of mind ("Paris" -> "Prague").
const MIN_ALIKE: f64 = 0.45;
/// The paste may show up in the box a little after it was sent.
const FIRST_READS: usize = 3;
/// Larger differences are not compared (words before times words after).
const MAX_COMPARED: usize = 1_000_000;
/// A paste this long is gone when under a third of its words are left.
const MIN_GONE_WORDS: usize = 3;
const MAX_WAITING: usize = 20;
const MAX_DISMISSED: usize = 500;

const DAYS_AND_MONTHS: &[&str] = &[
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

struct Word<'a> {
    text: &'a str,
    opens_sentence: bool,
}

/// The words without the punctuation around them.
fn words(text: &str) -> Vec<Word<'_>> {
    let mut found = Vec::new();
    let mut opens_sentence = true;
    for raw in text.split_whitespace() {
        let word = raw.trim_matches(|c: char| !c.is_alphanumeric());
        if !word.is_empty() {
            found.push(Word {
                text: word,
                opens_sentence,
            });
            opens_sentence = false;
        }
        let end = raw.trim_end_matches(['"', '\'', '\u{201d}', '\u{2019}', ')']);
        if end.ends_with(['.', '!', '?']) {
            opens_sentence = true;
        }
    }
    found
}

/// A run of words that became other words.
struct Change {
    removed: Range<usize>,
    added: Range<usize>,
}

/// The runs that differ, from a longest common subsequence, or `None` when
/// the texts differ too much to compare.
fn changes(before: &[&str], after: &[&str]) -> Option<Vec<Change>> {
    let same_start = before.iter().zip(after).take_while(|(a, b)| a == b).count();
    let same_end = before[same_start..]
        .iter()
        .rev()
        .zip(after[same_start..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let old = &before[same_start..before.len() - same_end];
    let new = &after[same_start..after.len() - same_end];
    let (rows, cols) = (old.len(), new.len());
    if rows.saturating_mul(cols) > MAX_COMPARED {
        return None;
    }
    // common[i][j] is the length for old[i..] and new[j..].
    let mut common = vec![vec![0u32; cols + 1]; rows + 1];
    for i in (0..rows).rev() {
        for j in (0..cols).rev() {
            common[i][j] = if old[i] == new[j] {
                common[i + 1][j + 1] + 1
            } else {
                common[i + 1][j].max(common[i][j + 1])
            };
        }
    }
    let mut found = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < rows || j < cols {
        let (from_i, from_j) = (i, j);
        while (i < rows || j < cols) && !(i < rows && j < cols && old[i] == new[j]) {
            if j >= cols || (i < rows && common[i + 1][j] >= common[i][j + 1]) {
                i += 1;
            } else {
                j += 1;
            }
        }
        if (from_i, from_j) != (i, j) {
            found.push(Change {
                removed: same_start + from_i..same_start + i,
                added: same_start + from_j..same_start + j,
            });
        }
        while i < rows && j < cols && old[i] == new[j] {
            i += 1;
            j += 1;
        }
    }
    Some(found)
}

/// First letters that sound alike, as Custom Words matching treats them.
fn first_sound(word: &str) -> Option<char> {
    Some(match word.chars().next()?.to_ascii_lowercase() {
        'k' | 'q' => 'c',
        'z' => 's',
        'j' => 'g',
        'e' | 'i' | 'o' | 'u' => 'a',
        other => other,
    })
}

fn letters(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Whether `to` is a name or term written over a mishearing of it. The same
/// idea as `suggestCustomWords` in `history/learnFromEdit.ts`, but stricter:
/// a fix in another app can be any edit, not one made to correct a dictation.
fn is_name_for(from: &str, to: &str, opens_sentence: bool) -> bool {
    let length = to.chars().count();
    if !(MIN_NAME_CHARS..=MAX_NAME_CHARS).contains(&length) {
        return false;
    }
    // Leaves out email addresses, links, paths and most secrets.
    if !to
        .chars()
        .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '.' | '&' | '+' | '#'))
        || !to.chars().any(char::is_alphabetic)
    {
        return false;
    }
    let parts: Vec<&str> = to.split(' ').collect();
    let has_capital = |part: &&str| part.chars().any(char::is_uppercase);
    if parts.len() > MAX_NAME_WORDS || !parts.iter().all(has_capital) {
        return false;
    }
    let lower = to.to_lowercase();
    if is_common_word(&lower) || DAYS_AND_MONTHS.contains(&lower.as_str()) {
        return false;
    }
    // "plan" -> "Plan", and a sentence's own capital, say nothing.
    let only_first = !to.chars().skip(1).any(char::is_uppercase);
    if only_first && (opens_sentence || from == lower) {
        return false;
    }
    first_sound(from) == first_sound(to)
        && strsim::normalized_levenshtein(&letters(from), &letters(to)) >= MIN_ALIKE
}

/// The box's words right after the paste, and which of them were pasted.
struct Pasted {
    words: Vec<String>,
    span: Range<usize>,
}

enum Look {
    Fixes(Vec<SuggestedWord>),
    /// The pasted words are no longer there: sent, cleared or rewritten.
    Gone,
}

impl Pasted {
    fn find(pasted: &str, text: &str) -> Option<Self> {
        let pasted: Vec<&str> = words(pasted).iter().map(|word| word.text).collect();
        let all: Vec<String> = words(text).iter().map(|w| w.text.to_string()).collect();
        if pasted.is_empty() {
            return None;
        }
        let start = all
            .windows(pasted.len())
            .rposition(|window| window.iter().zip(&pasted).all(|(a, b)| a == b))?;
        Some(Self {
            span: start..start + pasted.len(),
            words: all,
        })
    }

    fn look(&self, text: &str) -> Look {
        let before: Vec<&str> = self.words.iter().map(String::as_str).collect();
        let now = words(text);
        let after: Vec<&str> = now.iter().map(|word| word.text).collect();
        let Some(changes) = changes(&before, &after) else {
            return Look::Gone;
        };
        let mut kept = self.span.len();
        let mut fixes = Vec::new();
        for Change { removed, added } in changes {
            let inside = removed.start.max(self.span.start)..removed.end.min(self.span.end);
            kept -= inside.len();
            if inside.is_empty() || inside != removed || added.is_empty() {
                continue;
            }
            if removed.len() > MAX_HEARD_WORDS || added.len() > MAX_NAME_WORDS {
                continue;
            }
            let heard = before[removed].join(" ");
            let word = after[added.clone()].join(" ");
            if is_name_for(&heard, &word, now[added.start].opens_sentence) {
                fixes.push(SuggestedWord { word, heard });
            }
        }
        if (self.span.len() >= MIN_GONE_WORDS && kept * 3 < self.span.len())
            || (kept == 0 && fixes.is_empty())
        {
            return Look::Gone;
        }
        Look::Fixes(fixes)
    }
}

/// The names the user wrote over mishearings in `pasted`, from the box's text
/// each time it was read. A fix counts once two looks in a row show it, so a
/// half-typed word does not.
fn watch(pasted: &str, mut reads: impl Iterator<Item = String>) -> Vec<SuggestedWord> {
    let Some(start) = reads
        .by_ref()
        .take(FIRST_READS)
        .find_map(|text| Pasted::find(pasted, &text))
    else {
        return Vec::new();
    };
    let mut last: Vec<SuggestedWord> = Vec::new();
    let mut steady = Vec::new();
    for text in reads {
        let Look::Fixes(fixes) = start.look(&text) else {
            break;
        };
        steady = fixes
            .iter()
            .filter(|fix| last.contains(fix))
            .cloned()
            .collect();
        last = fixes;
    }
    steady
}

/// Adds the words that are new to the ones waiting for an answer; returns
/// whether there were any.
fn add_waiting(settings: &mut AppSettings, found: Vec<SuggestedWord>) -> bool {
    let mut any = false;
    for fix in found {
        let same = |word: &String| word.to_lowercase() == fix.word.to_lowercase();
        if settings.custom_words.iter().any(same)
            || settings.dismissed_words.iter().any(same)
            || settings.suggested_words.iter().any(|s| same(&s.word))
        {
            continue;
        }
        settings.suggested_words.push(fix);
        any = true;
    }
    let extra = settings.suggested_words.len().saturating_sub(MAX_WAITING);
    settings.suggested_words.drain(..extra);
    any
}

/// The user's answer: the word becomes a Custom Word, or is never offered
/// again.
fn settle(settings: &mut AppSettings, word: &str, add: bool) {
    let Some(at) = settings.suggested_words.iter().position(|s| s.word == word) else {
        return;
    };
    let word = settings.suggested_words.remove(at).word;
    let list = if add {
        &mut settings.custom_words
    } else {
        &mut settings.dismissed_words
    };
    if !list
        .iter()
        .any(|known| known.to_lowercase() == word.to_lowercase())
    {
        list.push(word);
    }
    let extra = settings.dismissed_words.len().saturating_sub(MAX_DISMISSED);
    settings.dismissed_words.drain(..extra);
}

pub use follow::{after_paste, answer};

mod follow {
    use super::{add_waiting, settle, watch};
    use crate::cursor_text::{may_read_front, HeldBox};
    use crate::settings::{get_settings, write_settings, AppSettings, PasteMethod};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};
    use tauri::{AppHandle, Emitter};

    const EVERY: Duration = Duration::from_secs(1);
    const FOR: Duration = Duration::from_secs(120);
    /// Several dictations in a row can each still be corrected.
    const MAX_FOLLOWED: usize = 4;

    static FOLLOWED: AtomicUsize = AtomicUsize::new(0);

    struct Place;

    impl Place {
        fn take() -> Option<Self> {
            let place = Self;
            // Dropping `place` gives a place over the limit back.
            (FOLLOWED.fetch_add(1, Ordering::SeqCst) < MAX_FOLLOWED).then_some(place)
        }
    }

    impl Drop for Place {
        fn drop(&mut self) {
            FOLLOWED.fetch_sub(1, Ordering::SeqCst);
        }
    }

    /// Follows the box `pasted` just went into for fixes to it.
    pub fn after_paste(app: &AppHandle, settings: &AppSettings, pasted: String) {
        if !settings.learn_fixes_enabled
            || settings.paste_method == PasteMethod::None
            || !may_read_front(settings)
        {
            return;
        }
        let Some(place) = Place::take() else { return };
        let app = app.clone();
        let started = std::thread::Builder::new()
            .name("learn-fixes".into())
            .spawn(move || {
                let _place = place;
                let Some(held) = HeldBox::focused() else {
                    return;
                };
                let end = Instant::now() + FOR;
                let mut wait = EVERY;
                let reads = std::iter::from_fn(|| {
                    std::thread::sleep(wait);
                    // Turning it off also ends the looks under way.
                    if Instant::now() >= end || !get_settings(&app).learn_fixes_enabled {
                        return None;
                    }
                    let started = Instant::now();
                    let text = held.text();
                    // A slow box is asked less often, so its app stays quick.
                    wait = EVERY.max(started.elapsed() * 40);
                    text
                });
                let found = watch(&pasted, reads);
                if found.is_empty() {
                    return;
                }
                let mut settings = get_settings(&app);
                if settings.learn_fixes_enabled && add_waiting(&mut settings, found) {
                    write_settings(&app, settings);
                    log::debug!("A corrected word is waiting on the Dictionary page");
                    let _ = app.emit("word-suggested", ());
                }
            });
        if let Err(error) = started {
            log::warn!("Could not follow the pasted text: {error}");
        }
    }

    pub fn answer(app: &AppHandle, word: &str, add: bool) {
        let mut settings = get_settings(app);
        settle(&mut settings, word, add);
        write_settings(app, settings);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fix(heard: &str, word: &str) -> SuggestedWord {
        SuggestedWord {
            word: word.into(),
            heard: heard.into(),
        }
    }

    /// Watches a box that shows each text for two looks.
    fn learned(pasted: &str, texts: &[&str]) -> Vec<SuggestedWord> {
        watch(
            pasted,
            texts
                .iter()
                .flat_map(|text| [text.to_string(), text.to_string()]),
        )
    }

    #[test]
    fn a_name_written_over_a_mishearing_is_found() {
        for (pasted, now, heard, word) in [
            (
                "Cache it in readies first.",
                "Cache it in Redis first.",
                "readies",
                "Redis",
            ),
            (
                "Deploy the cuba ernets cluster.",
                "Deploy the Kubernetes cluster.",
                "cuba ernets",
                "Kubernetes",
            ),
            (
                "Ask Ukshut to run it",
                "Ask Akshat to run it",
                "Ukshut",
                "Akshat",
            ),
            ("Push it to github", "Push it to GitHub", "github", "GitHub"),
            (
                "Built on react native today",
                "Built on React Native today",
                "react native",
                "React Native",
            ),
            ("readies", "Redis", "", ""),
        ] {
            let expected = if word.is_empty() {
                // Its capital may be only the sentence's.
                vec![]
            } else {
                vec![fix(heard, word)]
            };
            assert_eq!(learned(pasted, &[pasted, now]), expected, "{now}");
        }
    }

    #[test]
    fn other_edits_teach_nothing() {
        for (pasted, now) in [
            // A plain word, a change of mind and a day.
            ("Deploy it tonight", "Deploy it tomorrow"),
            ("We fly to Paris then", "We fly to Prague then"),
            ("Ask Bob about it", "Ask Sarah about it"),
            ("See you on Tuesday then", "See you on Thursday then"),
            // Only a capital, a sentence's own capital, an ordinary word.
            ("I like the plan", "I like the Plan"),
            ("Done. There plan works.", "Done. Their plan works."),
            ("ask there team", "ask Their team"),
            // Added, deleted, punctuation, a rewrite.
            ("Lunch at noon", "Lunch at noon with Redis"),
            ("I really think so", "I think so"),
            ("Lunch at noon", "Lunch, at noon!"),
            (
                "one two three four five six seven eight",
                "One Two Three Four Five six seven eight",
            ),
            // Nothing that looks like an address or a path.
            ("mail jon at example com", "mail Jon@Example.com"),
            ("open see users", "open C:\\Users"),
        ] {
            assert_eq!(learned(pasted, &[pasted, now]), vec![], "{now}");
        }
    }

    #[test]
    fn only_the_pasted_words_count() {
        // Text around the paste changes too; a fix outside it is not learned.
        let before = "Hi jon, notes: Cache it in readies first. Regards, akshit";
        let after = "Hi John, notes: Cache it in Redis first. Regards, Akshat";
        assert_eq!(
            learned("Cache it in readies first.", &[before, after]),
            vec![fix("readies", "Redis")]
        );
        // The paste never arrived, or not as its own words.
        assert_eq!(learned("in readies", &["", "in Redis"]), vec![]);
        assert_eq!(learned("in readies", &["xin readies", "xin Redis"]), vec![]);
        assert_eq!(learned("...", &["...", "Redis"]), vec![]);
    }

    #[test]
    fn a_fix_survives_sending_the_message() {
        let pasted = "Cache it in readies first";
        let fixed = "Cache it in Redis first";
        for sent in ["", "Message the team", "Next message about Kubernetes"] {
            assert_eq!(
                learned(pasted, &[pasted, fixed, sent]),
                vec![fix("readies", "Redis")],
                "{sent}"
            );
        }
        // A fix taken back is not kept.
        assert_eq!(learned(pasted, &[pasted, fixed, pasted]), vec![]);
    }

    #[test]
    fn a_half_typed_word_is_not_a_fix() {
        let reads = [
            "in readies now",
            "in Red now",
            "in Redi now",
            "in Redis now",
        ];
        let once = reads.iter().map(|text| text.to_string());
        assert_eq!(watch("in readies now", once.clone()), vec![]);
        let settled = once.chain(["in Redis now".to_string()]);
        assert_eq!(
            watch("in readies now", settled),
            vec![fix("readies", "Redis")]
        );
    }

    #[test]
    fn very_large_differences_are_not_compared() {
        let pasted = "alpha readies";
        let long: String = (0..2000).map(|i| format!("w{i} ")).collect();
        let other: String = (0..2000).map(|i| format!("v{i} ")).collect();
        let before = format!("{long}{pasted} end");
        assert_eq!(
            learned(pasted, &[&before, &format!("{other}alpha Redis x")]),
            vec![]
        );
        // A long unchanged text around the fix is fine.
        assert_eq!(
            learned(pasted, &[&before, &format!("{long}alpha Redis end")]),
            vec![fix("readies", "Redis")]
        );
    }

    #[test]
    fn a_word_waits_once_and_is_settled_by_the_answer() {
        let mut settings = crate::settings::get_default_settings();
        settings.custom_words = vec!["Postgres".into()];
        assert!(add_waiting(
            &mut settings,
            vec![fix("readies", "Redis"), fix("post gress", "postgres")]
        ));
        assert!(!add_waiting(&mut settings, vec![fix("reddish", "REDIS")]));
        assert_eq!(settings.suggested_words, vec![fix("readies", "Redis")]);

        settle(&mut settings, "Unknown", true);
        settle(&mut settings, "Redis", true);
        assert_eq!(settings.custom_words, ["Postgres", "Redis"]);
        assert!(settings.suggested_words.is_empty());

        // A dismissed word is not offered again.
        assert!(add_waiting(&mut settings, vec![fix("jon", "John")]));
        settle(&mut settings, "John", false);
        assert_eq!(settings.custom_words, ["Postgres", "Redis"]);
        assert!(!add_waiting(&mut settings, vec![fix("jawn", "John")]));

        let many = (0..30).map(|i| fix("x", &format!("Name{i}"))).collect();
        assert!(add_waiting(&mut settings, many));
        assert_eq!(settings.suggested_words.len(), MAX_WAITING);
        assert_eq!(settings.suggested_words[0].word, "Name10");
    }
}
