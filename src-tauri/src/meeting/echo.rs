//! Echo: on laptop speakers the microphone also hears the call, so its
//! transcriber writes the other people's words a second time under "You".
//! A microphone utterance is an echo when, near the same time, system audio
//! said most of its words in the same order. The check is on words, not
//! sound, so it works the same for every speech model and costs no audio work.

/// How far apart in time a microphone utterance and system audio may start
/// or end and still be the same sound (the two sources cut speech
/// differently).
pub const ECHO_SLACK_MS: u64 = 1_500;
/// The share of a microphone utterance's words, in percent, that system
/// audio said in the same order for it to count as an echo.
pub const ECHO_SHARE_PERCENT: usize = 70;
/// How many extra words system audio may have inside the stretch that
/// matches (the microphone hears the quieter words less well).
const EXTRA_WORDS: usize = 2;

/// Lower-case words without punctuation, so "Friday." and "friday" match.
pub fn words(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|word| {
            word.chars()
                .filter(|c| c.is_alphanumeric() || *c == '\'')
                .flat_map(char::to_lowercase)
                .collect::<String>()
        })
        .filter(|word| !word.is_empty())
        .collect()
}

/// Whether two spans of time are close enough to be the same sound.
pub fn near(a_start: u64, a_end: u64, b_start: u64, b_end: u64) -> bool {
    a_start <= b_end + ECHO_SLACK_MS && b_start <= a_end + ECHO_SLACK_MS
}

/// Whether `mic` repeats `heard`: some stretch of `heard` no longer than
/// `mic` plus a couple of words holds most of `mic`'s words in order.
/// Common words scattered through a long turn do not count, so the user's
/// own reply during someone else's turn is kept.
pub fn repeats(mic: &[String], heard: &[String]) -> bool {
    if mic.is_empty() || heard.is_empty() {
        return false;
    }
    let needed = (mic.len() * ECHO_SHARE_PERCENT).div_ceil(100);
    let found = mic.iter().filter(|word| heard.contains(word)).count();
    if found < needed {
        return false;
    }
    let width = (mic.len() + EXTRA_WORDS).min(heard.len());
    (0..=heard.len() - width).any(|start| in_order(mic, &heard[start..start + width]) >= needed)
}

/// The longest run of `a`'s words that appears in `b` in the same order.
fn in_order(a: &[String], b: &[String]) -> usize {
    let mut row = vec![0usize; b.len() + 1];
    for word in a {
        let mut diagonal = 0;
        for (j, other) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = if word == other {
                diagonal + 1
            } else {
                above.max(row[j])
            };
            diagonal = above;
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(mic: &str, heard: &str) -> bool {
        repeats(&words(mic), &words(heard))
    }

    #[test]
    fn the_same_words_are_an_echo_despite_case_and_punctuation() {
        assert!(check(
            "we can ship the build on friday",
            "We can ship the build on Friday."
        ));
    }

    #[test]
    fn a_misheard_or_missed_word_is_still_an_echo() {
        assert!(check(
            "We can ship a build on Friday.",
            "We can ship the build on Friday."
        ));
        assert!(check(
            "can ship the build Friday",
            "Okay. We can ship the build on Friday, I think."
        ));
    }

    #[test]
    fn a_reply_with_common_words_is_not_an_echo() {
        assert!(!check(
            "I think we should ship it now.",
            "Thanks everyone, I think the build is ready and we should look at it tomorrow."
        ));
        assert!(!check("Sounds good to me.", "Can you send the notes?"));
    }

    #[test]
    fn words_out_of_order_are_not_an_echo() {
        assert!(!check(
            "friday build the ship",
            "We ship the build on Friday."
        ));
    }

    #[test]
    fn nothing_heard_or_nothing_said_is_never_an_echo() {
        assert!(!check("Hello.", ""));
        assert!(!check("", "Hello."));
        assert!(!check("...", "Hello."));
    }

    #[test]
    fn spans_are_near_within_the_slack() {
        assert!(near(1_000, 2_000, 2_000 + ECHO_SLACK_MS, 5_000));
        assert!(!near(1_000, 2_000, 2_001 + ECHO_SLACK_MS, 5_000));
        assert!(near(10_000, 12_000, 0, 10_000 - ECHO_SLACK_MS));
    }
}
