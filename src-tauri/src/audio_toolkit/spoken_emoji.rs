//! Spoken emoji: "Sounds good, thumbs up emoji." becomes "Sounds good 👍".
//!
//! Only a known name straight before the word "emoji", at the end of a sentence
//! or before a mark, is turned into the picture. Talk about one stays as words:
//! "add a thumbs up emoji", "the heart emoji is broken", "heart emojis".

use once_cell::sync::Lazy;
use regex::{Captures, Regex};

const EMOJI: &[(&str, &str)] = &[
    ("smiley face", "🙂"),
    ("smiley", "🙂"),
    ("happy face", "😊"),
    ("grinning face", "😀"),
    ("laughing", "😂"),
    ("crying laughing", "😂"),
    ("tears of joy", "😂"),
    ("rolling on the floor laughing", "🤣"),
    ("winking", "😉"),
    ("winky face", "😉"),
    ("wink", "😉"),
    ("heart eyes", "😍"),
    ("sunglasses", "😎"),
    ("thinking", "🤔"),
    ("thinking face", "🤔"),
    ("sad face", "😢"),
    ("crying", "😢"),
    ("crying face", "😢"),
    ("angry face", "😠"),
    ("facepalm", "🤦"),
    ("shrug", "🤷"),
    ("shrugging", "🤷"),
    ("thumbs up", "👍"),
    ("thumbs down", "👎"),
    ("clapping hands", "👏"),
    ("clapping", "👏"),
    ("clap", "👏"),
    ("folded hands", "🙏"),
    ("praying hands", "🙏"),
    ("raised hands", "🙌"),
    ("flexed biceps", "💪"),
    ("muscle", "💪"),
    ("waving hand", "👋"),
    ("wave", "👋"),
    ("waving", "👋"),
    ("ok hand", "👌"),
    ("okay hand", "👌"),
    ("fingers crossed", "🤞"),
    ("crossed fingers", "🤞"),
    ("handshake", "🤝"),
    ("eyes", "👀"),
    ("red heart", "❤️"),
    ("heart", "❤️"),
    ("broken heart", "💔"),
    ("fire", "🔥"),
    ("sparkles", "✨"),
    ("star", "⭐"),
    ("party popper", "🎉"),
    ("party", "🎉"),
    ("rocket", "🚀"),
    ("light bulb", "💡"),
    ("lightbulb", "💡"),
    ("check mark", "✅"),
    ("checkmark", "✅"),
    ("cross mark", "❌"),
    ("warning", "⚠️"),
    ("hundred", "💯"),
    ("100", "💯"),
    ("birthday cake", "🎂"),
    ("coffee", "☕"),
    ("pizza", "🍕"),
    ("sun", "☀️"),
    ("trophy", "🏆"),
];

/// The recognizer sometimes writes "emoji" by its sound ("Imaji", "emaji").
static SPOKEN: Lazy<Regex> = Lazy::new(|| {
    let mut names: Vec<&str> = EMOJI.iter().map(|(name, _)| *name).collect();
    // The longest name first, so "broken heart" is not read as "heart".
    names.sort_by_key(|name| std::cmp::Reverse(name.len()));
    let names = names.join("|").replace(' ', "[ -]");
    Regex::new(&format!(
        r"(?i)(?P<before>^|[\w'’)%]+[,;]?\s+|[.!?…:]\s+)(?P<name>{names})[ -](?:emoji|emaji|imaji|imagi|emogi)(?P<after>[.,!?;:]|\s*$)"
    ))
    .unwrap()
});

/// Words that make the emoji something talked about, not typed.
const TALKED_ABOUT: &[&str] = &[
    "a", "an", "the", "this", "that", "your", "my", "our", "his", "her", "their", "any", "no",
    "every", "each", "another", "one", "same", "called", "named", "big", "little", "or", "and",
    "of", "with", "like", "new", "use", "for", "is", "as",
];

pub fn apply_spoken_emoji(text: &str) -> String {
    SPOKEN
        .replace_all(text, |found: &Captures| {
            let before = &found["before"];
            let word = before.trim_end().trim_end_matches([',', ';']);
            let paused = word.len() < before.trim_end().len();
            if !paused && TALKED_ABOUT.contains(&word.to_lowercase().as_str()) {
                return found[0].to_string();
            }
            let name = found["name"].to_lowercase().replace('-', " ");
            let Some((_, emoji)) = EMOJI.iter().find(|(known, _)| *known == name) else {
                return found[0].to_string();
            };
            // The picture ends the sentence itself, so its full stop goes.
            let after = found["after"].trim_end();
            let after = if after == "." { "" } else { after };
            let space = if before.is_empty() { "" } else { " " };
            format!("{word}{space}{emoji}{after}")
        })
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::apply_spoken_emoji;

    #[test]
    fn a_named_emoji_is_typed() {
        for (spoken, typed) in [
            ("Sounds good, thumbs up emoji.", "Sounds good 👍"),
            ("Sounds good. Thumbs up emoji.", "Sounds good. 👍"),
            ("See you there, smiley face Imaji.", "See you there 🙂"),
            ("Great work party popper emoji", "Great work 🎉"),
            (
                "That was funny, crying laughing emaji.",
                "That was funny 😂",
            ),
            ("Fire emoji, that was quick.", "🔥, that was quick."),
            ("Fire Imagi", "🔥"),
            ("Thanks, broken heart emoji.", "Thanks 💔"),
            (
                "We did it, rocket emoji! See you.",
                "We did it 🚀! See you.",
            ),
            ("Thumbs-up emoji", "👍"),
        ] {
            assert_eq!(apply_spoken_emoji(spoken), typed, "{spoken}");
        }
    }

    #[test]
    fn talk_about_an_emoji_stays() {
        for text in [
            "Add a thumbs up emoji.",
            "Please add a thumbs up emaji to the page.",
            "The heart emoji is broken.",
            "I like the fire emoji.",
            "Send heart emojis.",
            "Heart emoji support is missing.",
            "Do you know what an emoji is?",
            "Thumbs up from me.",
            "",
        ] {
            assert_eq!(apply_spoken_emoji(text), text, "{text}");
        }
    }

    #[test]
    fn every_name_is_listed_once() {
        for (i, (name, _)) in super::EMOJI.iter().enumerate() {
            assert!(super::EMOJI[..i].iter().all(|(other, _)| other != name));
            assert_eq!(*name, name.to_lowercase());
        }
    }
}
