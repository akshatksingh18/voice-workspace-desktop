//! "Hey Bhoji": finds the wake phrase in the text of something just said. The
//! phrase counts only as its very first words, and only whole. The speech
//! model does not know the name, so the spellings it writes for it count too.

/// The words after the phrase, or `None` when the text does not start with it.
/// Empty when nothing else was said.
pub fn after(text: &str) -> Option<&str> {
    let text = from_word(text);
    // "Hey Bhoji" is also written as one word: "Heboji".
    ["hey", "hay", "hei", "he"].iter().find_map(|hey| {
        let name = from_word(without(text, hey)?);
        name_end(name).map(|end| from_word(&name[end..]))
    })
}

fn from_word(text: &str) -> &str {
    text.trim_start_matches(|c: char| !c.is_alphanumeric())
}

fn without<'a>(text: &'a str, start: &str) -> Option<&'a str> {
    let head = text.get(..start.len())?;
    head.eq_ignore_ascii_case(start)
        .then(|| &text[start.len()..])
}

/// Where the name at the start of `text` ends.
fn name_end(text: &str) -> Option<usize> {
    let end = text
        .find(|c: char| !c.is_alphanumeric())
        .unwrap_or(text.len());
    let word = text[..end].to_ascii_lowercase();
    let rest = word.strip_prefix(['b', 'p', 'h'])?;
    let rest = rest.strip_prefix('h').unwrap_or(rest);
    let rest = rest.strip_prefix('o')?;
    // "Hey Bochi" is what it writes when others talk behind the user.
    let rest = (["zh", "ch", "j"].iter()).find_map(|middle| rest.strip_prefix(middle))?;
    matches!(rest, "e" | "i" | "ie" | "y" | "ee" | "ey").then_some(end)
}

#[cfg(test)]
mod tests {
    use super::after;

    #[test]
    fn the_phrase_opens_what_was_said() {
        for (text, rest) in [
            ("Hey Bhoji, what time is it?", "what time is it?"),
            ("Hey Boji set a timer", "set a timer"),
            ("Hey, Poji. Open Excel.", "Open Excel."),
            ("Hey Hoji, next", "next"),
            ("Heboji, pause", "pause"),
            ("Hebhoji.", ""),
            ("Hey Bochi. Pause.", "Pause."),
            ("… hey bhoji", ""),
        ] {
            assert_eq!(after(text), Some(rest), "{text}");
        }
    }

    #[test]
    fn nothing_else_does() {
        for text in [
            "",
            "Hey",
            "Bhoji, open Excel",
            "Hey, open Excel",
            "I said hey Bhoji",
            "Hey emoji",
            "Hey, bogey",
            "Hey, both",
            "Hey, hockey",
            "Hey bougie",
            "Hey Fuji",
            "Hey Bhaji",
            "Hey buddy, pause",
            "Hey bro",
            "Hey Bhojis",
            "Hey Siri",
            "Hey Google, play",
            "He bought an emoji",
            "Hé Bhoji",
        ] {
            assert_eq!(after(text), None, "{text}");
        }
    }
}
