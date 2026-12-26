//! To-do lists: notes whose lines are things to do. "Add milk to my shopping
//! list" writes in the note called "Shopping list"; without a name it is
//! "To-do". The lines are plain text, so the note can be edited as any other.

use super::names::{has_words, same_name};
use super::parse::{closing_words, Word};

pub const USUAL: &str = "To-do";
const OPEN: &str = "☐";
const DONE: &str = "☑";
/// A longer name is part of the sentence.
const MAX_NAME_WORDS: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListCommand {
    Add {
        item: String,
        list: String,
    },
    /// The list, or any of them.
    Done {
        item: String,
        list: Option<String>,
    },
    Show(String),
}

/// Whether a note with this title is a list.
pub fn is_list(title: &str) -> bool {
    same_name(title, USUAL) || title.to_lowercase().ends_with(" list")
}

pub(super) fn parse(words: &[Word]) -> Option<ListCommand> {
    let keys: Vec<&str> = words.iter().map(|word| word.key.as_str()).collect();
    match keys.as_slice() {
        ["add" | "put", ..] => {
            // From the end, but "to do list" is a name, not "to" a "do list".
            let at = (2..keys.len()).rev().find(|at| {
                matches!(keys[*at], "to" | "on" | "onto" | "in") && named(&keys[at + 1..]).is_some()
            });
            let (item, list) = match at {
                Some(at) => (&words[1..at], named(&keys[at + 1..])?),
                // "add to my shopping list milk"
                None if matches!(keys.get(1), Some(&("to" | "on"))) => {
                    let end = (3..keys.len()).find(|end| named(&keys[2..*end]).is_some())?;
                    (&words[end..], named(&keys[2..end])?)
                }
                None => return None,
            };
            Some(ListCommand::Add {
                item: some(closing_words(item))?,
                list,
            })
        }
        ["what's" | "whats", "on" | "in", rest @ ..]
        | ["what", "is", "on" | "in", rest @ ..]
        | ["show", "me", rest @ ..]
        | ["show", rest @ ..] => named(rest).map(ListCommand::Show),
        ["check" | "tick" | "cross" | "mark", ..] => done(words, &keys),
        _ => None,
    }
}

fn done(words: &[Word], keys: &[&str]) -> Option<ListCommand> {
    // "… on my shopping list"
    let list_at = (2..keys.len()).rev().find(|at| {
        matches!(keys[*at], "on" | "from" | "off" | "in") && named(&keys[at + 1..]).is_some()
    });
    let list = list_at.and_then(|at| named(&keys[at + 1..]));
    // "cross milk off my list" has its "off" there.
    let off_the_list = list_at.is_some_and(|at| keys[at] == "off");
    let end = list_at.unwrap_or(keys.len());
    let (words, keys) = (&words[..end], &keys[..end]);
    let last = keys.len().checked_sub(1)?;
    let item = match keys {
        // "as done" is often heard as "is done".
        ["mark", .., "as" | "is", "done" | "complete" | "completed" | "finished"] => {
            words.get(1..last - 1)?
        }
        ["mark", .., "done" | "complete"] => words.get(1..last)?,
        ["mark", ..] => return None,
        [_, "off", ..] => &words[2..],
        [_, .., "off"] => words.get(1..last)?,
        _ if off_the_list => &words[1..],
        _ => return None,
    };
    let item = match item {
        [article, rest @ ..] if matches!(article.key.as_str(), "the" | "my") => rest,
        _ => item,
    };
    Some(ListCommand::Done {
        item: some(closing_words(item))?,
        list,
    })
}

fn some(text: String) -> Option<String> {
    (!text.is_empty()).then_some(text)
}

/// The title of the list a name can mean, when it can mean one.
pub(super) fn title(name: &str) -> Option<String> {
    named(&name.split(' ').collect::<Vec<_>>())
}

fn named(keys: &[&str]) -> Option<String> {
    let keys = match keys {
        ["my" | "the" | "our" | "a", rest @ ..] => rest,
        _ => keys,
    };
    match keys {
        ["list"] | ["to-do" | "todo" | "to-dos" | "todos"] => return Some(USUAL.to_string()),
        ["to-do" | "todo", "list"] | ["to", "do", "list"] => return Some(USUAL.to_string()),
        _ => {}
    }
    let [name @ .., "list"] = keys else {
        return None;
    };
    const NOT_IN_A_NAME: &[&str] = &[
        "do", "to", "on", "in", "of", "the", "my", "our", "a", "this", "that", "off", "from",
    ];
    if name.is_empty()
        || name.len() > MAX_NAME_WORDS
        || name.iter().any(|word| NOT_IN_A_NAME.contains(word))
    {
        return None;
    }
    Some(capital(&format!("{} list", name.join(" "))))
}

pub fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// The note with one more thing at its end.
pub fn with_item(body: &str, item: &str) -> String {
    let gap = if body.is_empty() || body.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    format!("{body}{gap}{OPEN} {item}")
}

/// What is still to do on a line, without its box.
fn to_do(line: &str) -> Option<&str> {
    let line = line.trim();
    let finished = [DONE, "- [x]", "- [X]"];
    if finished.iter().any(|mark| line.starts_with(mark)) {
        return None;
    }
    let item = [OPEN, "- [ ]", "- ", "* "]
        .iter()
        .find_map(|mark| line.strip_prefix(mark))
        .unwrap_or(line)
        .trim();
    (!item.is_empty()).then_some(item)
}

/// The things still to do, in their order. Beside lines with a box, those
/// without one are headings.
pub fn open_items(body: &str) -> Vec<String> {
    let has_box = |line: &str| {
        let line = line.trim_start().to_lowercase();
        [OPEN, DONE, "- [ ]", "- [x]"]
            .iter()
            .any(|mark| line.starts_with(mark))
    };
    let boxes = body.lines().any(has_box);
    body.lines()
        .filter(|line| !boxes || has_box(line))
        .filter_map(to_do)
        .map(str::to_string)
        .collect()
}

/// The things still to do that `spoken` can mean: the one called that, or
/// those with its words in them.
pub fn matching(body: &str, spoken: &str) -> Vec<String> {
    let items: Vec<&str> = body.lines().filter_map(to_do).collect();
    if let Some(same) = items.iter().find(|item| same_name(spoken, item)) {
        return vec![same.to_string()];
    }
    let mut fits: Vec<String> = items
        .into_iter()
        .filter(|item| has_words(item, spoken))
        .map(str::to_string)
        .collect();
    fits.dedup();
    fits
}

/// The note with the first line for `item` ticked.
pub fn ticked(body: &str, item: &str) -> String {
    let mut found = false;
    body.split_inclusive('\n')
        .map(|line| {
            if found || to_do(line) != Some(item) {
                return line.to_string();
            }
            found = true;
            let ending = &line[line.trim_end_matches(['\r', '\n']).len()..];
            format!("{DONE} {item}{ending}")
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice_command::parse::spoken_words;

    fn add(item: &str, list: &str) -> ListCommand {
        ListCommand::Add {
            item: item.to_string(),
            list: list.to_string(),
        }
    }

    fn finish(item: &str, list: Option<&str>) -> ListCommand {
        ListCommand::Done {
            item: item.to_string(),
            list: list.map(str::to_string),
        }
    }

    #[test]
    fn list_commands() {
        let show = |list: &str| ListCommand::Show(list.to_string());
        for (heard, command) in [
            (
                "Add milk to my shopping list.",
                add("Milk", "Shopping list"),
            ),
            ("Add buy stamps to my to-do list.", add("Buy stamps", USUAL)),
            ("Add buy stamps to my to do list.", add("Buy stamps", USUAL)),
            ("Add call Sam to the list", add("Call Sam", USUAL)),
            (
                "Put oat milk on the grocery list please",
                add("Oat milk", "Grocery list"),
            ),
            (
                "Add go to the bank to my to-do list",
                add("Go to the bank", USUAL),
            ),
            (
                "Add to my shopping list: oat milk.",
                add("Oat milk", "Shopping list"),
            ),
            ("What's on my to-do list?", show(USUAL)),
            ("Show me the shopping list.", show("Shopping list")),
            ("What is on my list", show(USUAL)),
            ("Check off milk.", finish("Milk", None)),
            (
                "Tick milk off my shopping list",
                finish("Milk", Some("Shopping list")),
            ),
            ("Cross off milk on my list", finish("Milk", Some(USUAL))),
            ("Mark the stamps as done.", finish("Stamps", None)),
            ("Mark milk is done.", finish("Milk", None)),
        ] {
            assert_eq!(parse(&spoken_words(heard)), Some(command), "{heard}");
        }
        for heard in [
            "Add milk.",
            "Add to my list",
            "Add two and two",
            "Add him to the guest list of the party",
            "Check the oven.",
            "Mark my words.",
            "Check off",
            "What's on TV?",
            "Show me the way.",
            "The list is long",
        ] {
            assert_eq!(parse(&spoken_words(heard)), None, "{heard}");
        }
    }

    #[test]
    fn a_thing_is_added_and_ticked_in_the_note() {
        let body = with_item(&with_item("Weekend", "Milk"), "Oat milk");
        assert_eq!(body, "Weekend\n☐ Milk\n☐ Oat milk");
        assert_eq!(matching(&body, "milk"), ["Milk"]);
        assert_eq!(matching(&body, "oat"), ["Oat milk"]);
        assert!(matching(&body, "bread").is_empty());
        assert!(matching(&body, "ilk").is_empty());
        let body = ticked(&body, "Milk");
        assert_eq!(body, "Weekend\n☑ Milk\n☐ Oat milk");
        assert_eq!(matching(&body, "milk"), ["Oat milk"]);
        assert_eq!(open_items(&body), ["Oat milk"]);
        assert_eq!(open_items("Eggs\nMilk"), ["Eggs", "Milk"]);
        // Written by hand, and with Windows line ends.
        assert_eq!(
            ticked("- [ ] Call Sam\r\nEggs\r\n", "Eggs"),
            "- [ ] Call Sam\r\n☑ Eggs\r\n"
        );
        let two = "☐ Call Sam\n☐ Call Ann";
        assert_eq!(matching(two, "call").len(), 2);
    }

    #[test]
    fn only_a_list_is_a_list() {
        assert!(is_list("To-do") && is_list("Shopping list") && is_list("to do"));
        assert!(!is_list("Listening") && !is_list("Quick notes") && !is_list("Playlist"));
    }
}
