//! "Send it" said as the last sentence of a dictation: the words are left out
//! and Enter is pressed after the paste. Opt-in.
//!
//! Only a sentence of its own counts, so "when the report is ready, send it"
//! is typed as said. Speech models write a period (or a question mark) where
//! the speaker paused, which is what tells the two apart.

const COMMAND: &str = "send it";

/// The text without the closing "Send it.", and whether there was one. The
/// text is empty when nothing else was said.
pub fn split(text: &str) -> (&str, bool) {
    let said = text.trim_end().trim_end_matches(['.', '!', '?', ',']);
    let Some(at) = said.len().checked_sub(COMMAND.len()) else {
        return (text, false);
    };
    if !said.is_char_boundary(at) || !said[at..].eq_ignore_ascii_case(COMMAND) {
        return (text, false);
    }
    let before = &said[..at];
    let rest = before.trim_end();
    let own_sentence = rest.is_empty()
        || before[rest.len()..].contains('\n')
        || (rest.len() < before.len()
            && rest
                .trim_end_matches(['"', '\'', '\u{201d}', '\u{2019}', ')'])
                .ends_with(['.', '!', '?', '\u{2026}']));
    if own_sentence {
        (rest, true)
    } else {
        (text, false)
    }
}

#[cfg(test)]
mod tests {
    use super::split;

    #[test]
    fn a_closing_send_it_is_taken_off() {
        for (said, left) in [
            (
                "See you at the station tomorrow. Send it.",
                "See you at the station tomorrow.",
            ),
            // As speech models also write it.
            ("I will look tonight. Send it?", "I will look tonight."),
            ("Can you review it? send it", "Can you review it?"),
            (
                "He said \u{201c}yes.\u{201d} Send it!",
                "He said \u{201c}yes.\u{201d}",
            ),
            ("1. Milk\n2. Eggs\n\nSend it. ", "1. Milk\n2. Eggs"),
            ("Send it.", ""),
        ] {
            assert_eq!(split(said), (left, true), "{said}");
        }
    }

    #[test]
    fn send_it_inside_a_sentence_is_typed() {
        for said in [
            "When the report is ready, send it.",
            "If it looks fine, just send it.",
            "I will finish the draft and then send it.",
            "Send it. Then call me.",
            "Send it to Sam.",
            "Please resend it.",
            "Done.Send it.",
            "Send item",
            "it",
            "\u{e9}\u{e9}\u{e9}\u{e9}",
            "",
        ] {
            assert_eq!(split(said), (said, false), "{said}");
        }
    }
}
