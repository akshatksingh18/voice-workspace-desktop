//! Email layout with no spoken commands, as Wispr Flow's Email style does.
//!
//! A dictation that opens with a greeting to someone ("Hi Sam,", "Dear
//! Priya,", "Hello team,", "Good morning everyone,") and ends with a sign-off
//! ("Thanks, Alex.", "Best regards, Alex.", "Thank you.") is laid out as an
//! email: the greeting on its own line, a blank line, the body, a blank line,
//! the sign-off and the name on the line below it. In an email app (the Style
//! page sorts the app in front) the greeting alone is enough.
//!
//! Said without pauses, "Hey Sarah just wanted to … thanks John." is an
//! email too: a greeting and one name with no comma, and a sign-off with a
//! name and no mark before it; a question run on inside its body gets its
//! own sentence.
//!
//! Text the dictation already laid out ("new line", "new paragraph"), a
//! greeting with no one named ("Hey, that's great"), a greeting with no body
//! and a sign-off inside a sentence ("send it by Friday, thanks") stay as
//! written.

use once_cell::sync::Lazy;
use regex::Regex;

/// The people a greeting names: a group ("team", "everyone") or up to three
/// capitalized names ("Sam and Priya"). The spoken layout uses it too.
pub(crate) const GREETED: &str = r"(?:team|all|everyone|everybody|folks|there|[A-Z][\w'’-]*)(?:\s+(?:and\s+)?[A-Z][\w'’-]*){0,2}";

/// A greeting at the start, the people it names and the text after it.
static GREETING: Lazy<Regex> = Lazy::new(|| {
    Regex::new(&format!(
        r"^(?P<greet>Hi|Hello|Hey|Dear|Good (?:morning|afternoon|evening))(?:,?\s+(?P<name>{GREETED}))?\s*[,.!:]\s+(?P<rest>\S.*)$"
    ))
    .unwrap()
});

/// A greeting with one name and no mark, then the body in lowercase ("Hey
/// Sarah just wanted to …"); only with a named sign-off at the end.
static UNMARKED_GREETING: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"^(?P<greet>Hi|Hello|Hey|Dear)\s+(?P<name>[A-Z][\w'’-]*)\s+(?P<rest>[a-z].*)$")
        .unwrap()
});

/// Words that make the name after "Hi" the subject of a sentence ("Hey Sarah
/// is here").
const NOT_A_BODY_START: &[&str] = &[
    "is", "was", "and", "or", "said", "says", "has", "had", "will", "would", "can", "could", "did",
    "does", "isn't", "wasn't", "won't", "can't",
];

/// Words before an unmarked "thank you Alex" that keep it in the sentence
/// ("I wanted to say thank you Alex").
const KEEPS_SIGN_OFF: &[&str] = &[
    "say", "said", "says", "to", "and", "my", "our", "a", "with", "for", "of", "in", "big",
    "special", "the", "no", "many", "give", "gave", "send", "sent", "express", "owe",
];

/// A sign-off ending the dictation, after a sentence or a comma (or, with a
/// name, after no mark at all), with the writer's name when one is said.
static SIGN_OFF: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"^(?P<body>.*?)(?P<before>[.!?,])?\s+(?P<sign>(?i:thanks(?: again| so much)?|thank you(?: so much)?|many thanks|best(?: regards| wishes)?|kind regards|warm regards|regards|cheers|sincerely|talk soon|take care))(?:,?\s+(?P<name>[A-Z][\w'’-]*(?:\s+[A-Z][\w'’-]*)?))?(?P<end>[.!]?)$",
    )
    .unwrap()
});

/// A lowercase word right after an opening greeting or "Thanks" ("Hi sam,",
/// "Thanks, priya!").
static NAME_AFTER_GREETING: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"^(?:Hi|Hello|Hey|Dear|Thanks|Thank you|Good (?:morning|afternoon|evening)),?\s+(?P<name>[a-z][a-z'’-]{2,})(?:[,.!:?\n]|$)",
    )
    .unwrap()
});

/// A lowercase word after a sign-off that ends the dictation ("… Thanks,
/// alex.").
static NAME_AFTER_SIGN_OFF: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"(?:^|[.!?,]\s+)(?i:thanks(?: again| so much)?|thank you(?: so much)?|many thanks|best(?: regards| wishes)?|kind regards|warm regards|regards|cheers|sincerely|talk soon|take care),?\s+(?P<name>[a-z][a-z'’-]{2,})[.!]?$",
    )
    .unwrap()
});

/// Words of address that are not names, though the common-words list lacks
/// them ("Thanks, lol", "Hey bro").
const NOT_NAMES: &[&str] = &[
    "madam", "bro", "bros", "yall", "y'all", "y’all", "lol", "haha", "okay", "sweetie", "hun",
    "fam", "tho", "kiddo", "mr", "mrs", "doc", "sis", "xoxo", "btw",
];

/// Capitalizes a name the recognizer wrote in lowercase right after a
/// greeting or before the end after a sign-off ("Thanks, priya!" -> "Thanks,
/// Priya!"). A common English word there ("Hi everyone", "Thanks, guys")
/// stays.
pub fn capitalize_greeted_names(text: &str) -> String {
    let mut out = text.to_string();
    for pattern in [&*NAME_AFTER_GREETING, &*NAME_AFTER_SIGN_OFF] {
        let Some(name) = pattern.captures(&out).and_then(|caps| caps.name("name")) else {
            continue;
        };
        let word = name.as_str();
        if super::text::is_common_word(word) || NOT_NAMES.contains(&word) {
            continue;
        }
        let range = name.range();
        let capitalized = capitalize_first(word);
        out.replace_range(range, &capitalized);
    }
    out
}

fn capitalize_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Lays `text` out as an email when it opens with a greeting and ends with a
/// sign-off, or (with `greeting_alone`, for an email app) opens with a
/// greeting; anything else is returned unchanged.
pub fn lay_out_email(text: &str, greeting_alone: bool) -> String {
    let trimmed = text.trim();
    if trimmed.contains('\n') {
        return text.to_string();
    }
    let (greeting, unmarked_greeting) = match GREETING.captures(trimmed) {
        Some(greeting) => (greeting, false),
        None => match UNMARKED_GREETING.captures(trimmed) {
            Some(greeting) => (greeting, true),
            None => return text.to_string(),
        },
    };
    if unmarked_greeting {
        let first = greeting["rest"].split_whitespace().next().unwrap_or("");
        if NOT_A_BODY_START.contains(&first) {
            return text.to_string();
        }
    }
    let greet = &greeting["greet"];
    let name = greeting.name("name").map(|m| m.as_str());
    // "Hey, that's great" greets no one; a "Good morning" is a greeting alone.
    if name.is_none() && !greet.starts_with("Good") {
        return text.to_string();
    }
    let rest = &greeting["rest"];

    let mut body = rest.to_string();
    let mut closing: Option<String> = None;
    if let Some(sign) = SIGN_OFF.captures(rest) {
        let said = capitalize_first(&sign["sign"]);
        let signer = sign.name("name").map(|m| m.as_str());
        let mark = sign.name("before").map(|m| m.as_str());
        let after_comma = mark == Some(",");
        // A bare "Best" needs a name, and so does a sign-off after a comma
        // ("send it by Friday, thanks" is one sentence) or after no mark
        // ("… end of week thanks John"), except "Best" ("at Best Buy").
        let word_before = sign["body"]
            .rsplit(char::is_whitespace)
            .next()
            .unwrap_or("")
            .to_lowercase();
        let unmarked_ok =
            signer.is_some() && said != "Best" && !KEEPS_SIGN_OFF.contains(&word_before.as_str());
        let bare = match mark {
            None => !unmarked_ok,
            Some(_) => signer.is_none() && (said == "Best" || after_comma),
        };
        if !bare {
            let before = match mark {
                Some(",") | None => ".",
                Some(mark) => mark,
            };
            body = format!("{}{}", &sign["body"], before);
            closing = Some(match signer {
                // "Hi Sam, … Thanks, Sam." thanks the reader.
                Some(signer) if Some(signer) == name => {
                    let end = if sign["end"].is_empty() {
                        "."
                    } else {
                        &sign["end"]
                    };
                    format!("{said}, {signer}{end}")
                }
                Some(signer) => format!("{said},\n{signer}"),
                None => {
                    let end = if sign["end"].is_empty() {
                        "."
                    } else {
                        &sign["end"]
                    };
                    format!("{said}{end}")
                }
            });
        }
    }
    if closing.is_none() && (!greeting_alone || unmarked_greeting) {
        return text.to_string();
    }
    if unmarked_greeting || closing.is_some() {
        body = super::punctuation::split_questions_in_body(&body);
    }
    if body.split_whitespace().count() < 2 {
        return text.to_string();
    }

    let mut out = match name {
        Some(name) => format!("{greet} {name},"),
        None => format!("{greet},"),
    };
    out.push_str("\n\n");
    out.push_str(&capitalize_first(body.trim()));
    if let Some(closing) = closing {
        out.push_str("\n\n");
        out.push_str(&closing);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_greeting_and_a_sign_off_make_an_email() {
        // Lab F125–F127, F130.
        for (heard, written) in [
            (
                "Hi Sam, I wanted to check on the quarterly report. Can you send it by Friday? Thanks, Alex.",
                "Hi Sam,\n\nI wanted to check on the quarterly report. Can you send it by Friday?\n\nThanks,\nAlex",
            ),
            (
                "Dear Priya, thank you for the quick reply. I will review the contract tomorrow. Best regards, Alex.",
                "Dear Priya,\n\nThank you for the quick reply. I will review the contract tomorrow.\n\nBest regards,\nAlex",
            ),
            (
                "Hello team, the release is ready for testing. Please report any issues by Monday. Cheers, Alex.",
                "Hello team,\n\nThe release is ready for testing. Please report any issues by Monday.\n\nCheers,\nAlex",
            ),
            (
                "Good morning, everyone. The meeting moved to Thursday. Thank you.",
                "Good morning everyone,\n\nThe meeting moved to Thursday.\n\nThank you.",
            ),
            (
                "Good morning everyone. The meeting moved to Thursday. Thank you.",
                "Good morning everyone,\n\nThe meeting moved to Thursday.\n\nThank you.",
            ),
            (
                "Hi Sam and Priya, the draft is attached. Thanks again, Alex Kim.",
                "Hi Sam and Priya,\n\nThe draft is attached.\n\nThanks again,\nAlex Kim",
            ),
            (
                "Hi Sam, the draft is attached, thanks, Alex.",
                "Hi Sam,\n\nThe draft is attached.\n\nThanks,\nAlex",
            ),
            (
                "Hi Sam, the fix is in. Thanks, Sam.",
                "Hi Sam,\n\nThe fix is in.\n\nThanks, Sam.",
            ),
        ] {
            assert_eq!(lay_out_email(heard, false), written, "{heard}");
        }
    }

    #[test]
    fn names_after_a_greeting_or_sign_off_get_a_capital() {
        // Lab F09.
        for (heard, written) in [
            ("Thanks, priya!", "Thanks, Priya!"),
            (
                "Hi sam, can you send the report?",
                "Hi Sam, can you send the report?",
            ),
            (
                "Hi Sam, the draft is attached. Thanks, alex.",
                "Hi Sam, the draft is attached. Thanks, Alex.",
            ),
            (
                "Dear ananya,\nThe contract is ready.",
                "Dear Ananya,\nThe contract is ready.",
            ),
            (
                "Hi everyone, the build is green.",
                "Hi everyone, the build is green.",
            ),
            ("Thanks, guys!", "Thanks, guys!"),
            ("Hey bro, are you coming?", "Hey bro, are you coming?"),
            ("Thanks, lol.", "Thanks, lol."),
            ("Hi sam and priya are here.", "Hi sam and priya are here."),
            ("I sent it to priya. Thanks.", "I sent it to priya. Thanks."),
        ] {
            assert_eq!(capitalize_greeted_names(heard), written, "{heard}");
        }
    }

    #[test]
    fn a_capitalized_signer_completes_the_email() {
        // The transcription pipeline capitalizes names before the layout, so a
        // lowercase signer still gets its own line.
        let heard = "Hi sam, the draft is attached. Thanks, alex.";
        assert_eq!(lay_out_email(heard, false), heard);
        assert_eq!(
            lay_out_email(&capitalize_greeted_names(heard), false),
            "Hi Sam,\n\nThe draft is attached.\n\nThanks,\nAlex"
        );
    }

    #[test]
    fn other_dictations_stay() {
        for text in [
            // Lab F128, F129: no sign-off, or no greeting.
            "Hi Sam, can you call me when you are free?",
            "Thanks for the update, the build is green.",
            "Hey, that's great. Thanks, Sam.",
            "Hi Sam, can you send it by Friday, thanks.",
            "Hi Sam, the fix is in. Best.",
            "Hi Sam, thanks, Alex.",
            "Dear team\nThe release is ready\nThanks.",
            "History is the best.",
            "Hi there.",
            // Without pauses, but not an email.
            "Hey Sarah is here thanks John.",
            "Hi Sam, check the price at Best Buy.",
            "Hi Sam, I wanted to say thank you Alex.",
            "Hey Sarah just checking in.",
        ] {
            assert_eq!(lay_out_email(text, false), text, "{text}");
        }
    }

    #[test]
    fn an_email_said_without_pauses_is_laid_out() {
        // Lab messy clip M07, as the recognizer writes it.
        assert_eq!(
            lay_out_email(
                "Hey Sarah just wanted to follow up on the proposal can you send the numbers by end of week thanks John.",
                false
            ),
            "Hey Sarah,\n\nJust wanted to follow up on the proposal. Can you send the numbers by end of week?\n\nThanks,\nJohn"
        );
        assert_eq!(
            lay_out_email("Hi Sam, the draft is attached thanks Alex.", false),
            "Hi Sam,\n\nThe draft is attached.\n\nThanks,\nAlex"
        );
    }

    #[test]
    fn in_an_email_app_the_greeting_is_enough() {
        assert_eq!(
            lay_out_email("Hi Sam, can you call me when you are free?", true),
            "Hi Sam,\n\nCan you call me when you are free?"
        );
        assert_eq!(
            lay_out_email("Hey, that's great.", true),
            "Hey, that's great."
        );
        assert_eq!(
            lay_out_email("Hi Sam, the draft is attached. Thanks, Alex.", true),
            "Hi Sam,\n\nThe draft is attached.\n\nThanks,\nAlex"
        );
    }
}
