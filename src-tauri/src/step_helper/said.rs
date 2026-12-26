//! Requests that say what is in the window, read without a model: "set the
//! title to lunch, turn on all day and press save", "sort by price", "my email
//! is …". That takes no time, where the model needs seconds. Only what is
//! certain counts: every word has to have its place, and only one control may
//! fit. Anything else is for the model.

use super::ask::{act_for, Plan};
use super::rules::{plain, same_words, was_said, Act, Role};
use super::steps::Seen;
use crate::voice_command::parse::{count, whole};

/// Longer ones are a story, not a list of steps.
const MAX_WORDS: usize = 80;
/// Lists opened for one request.
const MAX_OPENED: usize = 3;
const PRESSED: &[Role] = &[
    Role::Button,
    Role::Link,
    Role::MenuItem,
    Role::Tab,
    Role::Item,
    Role::Radio,
];
const FILLED: &[Role] = &[Role::TextBox, Role::List, Role::Check];
/// Said after a name without being part of it: "the save button".
const KINDS: &[&str] = &[
    "button", "link", "tab", "box", "field", "checkbox", "list", "switch", "option",
];
/// Said before what is wanted.
const POLITE: &[&str] = &[
    "please",
    "now",
    "just",
    "also",
    "and",
    "then",
    "can you",
    "could you",
];
/// What a step can begin with.
const VERBS: &[&str] = &[
    "set", "change", "fill", "put", "type", "write", "enter", "turn", "switch", "check", "tick",
    "enable", "uncheck", "untick", "disable", "press", "click", "tap", "hit", "push", "open", "go",
    "choose", "pick", "select", "scroll",
];

/// Said around what is meant.
const AROUND: &[&str] = &[
    "the", "a", "an", "my", "our", "your", "this", "that", "these", "those", "it", "them", "me",
    "i", "im", "id", "ill", "am", "is", "are", "be", "to", "of", "for", "in", "at", "by", "from",
    "with", "as", "and", "what", "which", "please", "just", "now", "want", "need", "would", "like",
    "could", "can", "you", "lets", "let", "have", "should", "here", "there",
];
/// Names of kinds of things: "the privacy page", "the open ones".
const THINGS: &[&str] = &[
    "button", "link", "tab", "box", "field", "checkbox", "list", "option", "page", "form", "item",
    "setting", "file", "folder", "thing", "ones", "menu", "section", "screen",
];
const TO_PICK: &[&str] = &[
    "set", "change", "make", "switch", "choose", "pick", "select", "use", "show", "view", "put",
    "only", "get", "take",
];
const TO_TICK: &[&str] = &[
    "turn", "switch", "set", "make", "enable", "activate", "check", "tick", "mark", "done", "put",
    "only", "show", "use", "on",
];
const TO_UNTICK: &[&str] = &[
    "off",
    "disable",
    "deactivate",
    "uncheck",
    "untick",
    "dont",
    "not",
    "no",
    "without",
];
const TO_OPEN: &[&str] = &[
    "press", "click", "tap", "hit", "push", "open", "go", "show", "take", "select", "choose",
    "pick", "view", "see",
];
/// For buttons only: "make a new folder".
const TO_START: &[&str] = &["make", "create", "start", "do", "write", "add"];
/// Not missed when a name has them and the request does not.
const QUIET: &[&str] = &[
    "the", "a", "an", "my", "your", "this", "of", "and", "turn", "switch",
];
const TO_RAISE: &[&str] = &[
    "up", "raise", "increase", "higher", "more", "bigger", "larger", "brighter", "louder",
];
const TO_LOWER: &[&str] = &[
    "down", "lower", "decrease", "reduce", "less", "smaller", "darker", "dim", "quieter",
];
const HIGHEST: &[&str] = &["max", "maximum", "full", "highest", "top"];
const LOWEST: &[&str] = &["min", "minimum", "lowest"];
/// Said around a slider's name.
const TO_SLIDE: &[&str] = &[
    "turn", "bring", "move", "drag", "slide", "percent", "slider", "level", "bit", "little", "all",
    "way", "much",
];

/// It is about a date or time box, which the helper cannot fill in.
pub fn names_a_date(request: &str, seen: &Seen) -> bool {
    seen.dates.iter().any(|name| was_said(bare(name), request))
}

/// "Undo that", said while the card shows what the helper changed.
pub fn asks_to_put_back(request: &str) -> bool {
    let request = plain(request);
    let request = request.strip_prefix("please ").unwrap_or(&request);
    [
        "undo",
        "undo it",
        "undo that",
        "undo this",
        "undo everything",
        "put it back",
        "put that back",
        "put everything back",
        "put it all back",
        "change it back",
        "take it back",
    ]
    .contains(&request.strip_suffix(" please").unwrap_or(request))
}

/// How something begins that is no request.
const QUESTIONS: &[&str] = &[
    "is", "are", "was", "were", "does", "did", "has", "why", "how", "what", "who", "when", "where",
    "which", "should",
];
/// Never explained by the title of the window.
const DECIDES: &[&str] = &[
    "off", "on", "dont", "not", "no", "never", "without", "all", "except", "but", "every", "stop",
];
/// Left out of a name without changing what it is: "my email" for "E-mail
/// address (required)".
const LEFT_OUT: &[&str] = &[
    "address", "number", "field", "box", "text", "body", "enter", "type", "profile", "url", "link",
    "line", "optional", "required", "here", "the", "a", "an", "your", "my",
];
/// Names that can also be what to do: "message Ann", "place the order".
const ALSO_VERBS: &[&str] = &[
    "name", "title", "message", "email", "mail", "place", "address", "search", "note", "comment",
    "text", "phone", "call", "copy", "date", "book", "order", "file", "label", "tag", "post",
    "contact", "number", "amount", "time", "code", "find", "filter", "reply", "subject",
];
/// Between a name and its text.
const IS: &[&str] = &[
    "should be",
    "should say",
    "to be",
    "is",
    "are",
    "to",
    "as",
    "with",
    "called",
    "named",
];
/// The other word for the same.
const SAME: &[(&str, &str)] = &[
    ("remove", "delete"),
    ("cart", "basket"),
    ("color", "colour"),
    ("picture", "photo"),
];
const ORDINALS: &[&str] = &[
    "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth",
];
const NUMBERS: &[&str] = &[
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
    "eleven", "twelve",
];

/// A word so that "sharing" and "share", "two" and "2" are the same.
fn stem(word: &str) -> String {
    if let Some(number) = NUMBERS.iter().position(|number| *number == word) {
        return number.to_string();
    }
    let cut = |end: &str| word.strip_suffix(end).filter(|rest| rest.len() > 3);
    let word = cut("ing")
        .or_else(|| cut("s").filter(|rest| !rest.ends_with('s')))
        .unwrap_or(word);
    let word = SAME
        .iter()
        .find(|(one, _)| *one == word)
        .map_or(word, |(_, other)| other);
    let short = word.strip_suffix('e').filter(|rest| rest.len() > 2);
    short.unwrap_or(word).to_string()
}

pub fn stems(text: &str) -> Vec<String> {
    let text = plain(text).replace("e mail", "email");
    text.split(' ')
        .filter(|word| !word.is_empty())
        .map(stem)
        .collect()
}

/// Without what stands in brackets: "Phone number (optional)", "Basket (2)".
fn bare(name: &str) -> &str {
    name.split_once(" (").map_or(name, |(name, _)| name)
}

fn among(word: &str, lists: &[&[&str]]) -> bool {
    lists
        .iter()
        .any(|list| list.iter().any(|one| stem(one) == word))
}

pub fn is_number(word: &str) -> bool {
    word.chars().all(|c| c.is_ascii_digit())
}

/// The one number in a few words, in digits: "five", "20 people".
pub fn only_number(text: &str) -> Option<String> {
    let mut numbers = stems(text).into_iter().filter(|word| is_number(word));
    numbers.next().filter(|_| numbers.next().is_none())
}

/// Numbers from thirteen on in digits, as people write them: the speech model
/// writes "40" in a long sentence and "forty" in a short one. A name keeps its
/// words ("Twenty One Pilots"), and so does a day ("the twenty fifth").
pub fn in_digits(request: &str) -> String {
    let words: Vec<&str> = request.split_whitespace().collect();
    let named = |word: &str| word.starts_with(char::is_uppercase);
    let bare_end = |word: &str| word.trim_end_matches(|c: char| !c.is_alphanumeric()).len();
    let mut text: Vec<String> = Vec::new();
    let mut at = 0;
    while at < words.len() {
        // Up to a comma: "forty, five" are two numbers.
        let ahead = &words[at..];
        let stop = ahead.iter().position(|word| bare_end(word) < word.len());
        let ahead = &ahead[..stop.map_or(ahead.len(), |stop| stop + 1)];
        let parts: Vec<(String, usize)> = ahead
            .iter()
            .enumerate()
            .flat_map(|(at, word)| {
                let parts = plain(word);
                let parts = parts.split(' ').map(|part| (part.to_string(), at));
                parts.collect::<Vec<_>>()
            })
            .collect();
        let keys: Vec<&str> = parts.iter().map(|(part, _)| part.as_str()).collect();
        let number = count(&keys).filter(|(value, _)| *value > 12 && whole(keys[0]).is_none());
        let number = number.and_then(|(value, used)| {
            let last = parts[used - 1].1;
            let is_day = parts
                .get(used)
                .is_some_and(|(next, at)| *at == last || ORDINALS.contains(&next.as_str()));
            let is_name = ahead[1..=last].iter().any(|word| named(word))
                || (!text.is_empty() && named(ahead[0]));
            (!is_day && !is_name).then_some((value, last))
        });
        let (piece, last) = match number {
            Some((value, last)) => (
                format!("{value}{}", &ahead[last][bare_end(ahead[last])..]),
                last,
            ),
            None => (ahead[0].to_string(), 0),
        };
        text.push(piece);
        at += last + 1;
    }
    text.join(" ")
}

/// "Is dark mode on" asks for nothing to be done, whatever the model thinks.
const YES_OR_NO: &[&str] = &["is", "are", "was", "were", "does", "did", "has", "should"];

/// "Don't send it yet": nothing may be pressed for it. What follows an "and"
/// or a comma can still ask for something.
pub fn says_not_to(request: &str) -> bool {
    let words: Vec<&str> = request.split_whitespace().collect();
    let keys: Vec<String> = words.iter().map(|word| plain(word)).collect();
    let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
    let goes_on = ["and", "but", "then", "just", "only", "instead"];
    matches!(keys.as_slice(), ["dont" | "never", ..] | ["do", "not", ..])
        && !keys.iter().any(|key| goes_on.contains(key))
        && !words[..words.len() - 1]
            .iter()
            .any(|word| word.ends_with([',', '.', ';', '!', '?']))
}

/// The lists that the request can be about and that do not tell their options
/// while they are closed.
pub fn lists_to_open(request: &str, seen: &Seen) -> Vec<usize> {
    let said = stems(&plain(request));
    let picks = said
        .iter()
        .any(|word| ["choose", "pick", "select"].contains(&word.as_str()));
    let lists = seen.controls.iter().enumerate();
    lists
        .filter(|(_, one)| one.role == Role::List && one.options.is_empty())
        .filter(|(_, one)| {
            let name = stems(bare(&one.name));
            picks
                || name
                    .iter()
                    .any(|word| said.contains(word) && !among(word, &[AROUND, THINGS]))
        })
        .map(|(index, _)| index)
        .take(MAX_OPENED)
        .collect()
}

/// The steps up to the first press, which may change the window, and the words
/// that are left for after it.
pub fn read(request: &str, seen: &Seen) -> Option<(Plan, String)> {
    let mut words: Vec<&str> = request.split_whitespace().collect();
    if words.last().is_some_and(|word| plain(word) == "please") {
        words.pop();
    }
    let asks = words.first().map(|word| plain(word)).unwrap_or_default();
    if YES_OR_NO.contains(&asks.as_str()) {
        return Some((Plan::default(), String::new()));
    }
    if words.is_empty() || words.len() > MAX_WORDS || QUESTIONS.contains(&asks.as_str()) {
        return None;
    }
    let keys: Vec<String> = words.iter().map(|word| plain(word)).collect();
    let has_box = |name: &str| {
        let boxes = seen.controls.iter();
        let mut boxes = boxes.filter(|one| one.role == Role::TextBox);
        boxes.any(|one| plain(&one.name) == name)
    };
    let from = keys.iter().position(|key| key == "from");
    let to = keys.iter().rposition(|key| key == "to");
    let one = |key: &str, after: usize| keys[after..].iter().filter(|one| *one == key).count() == 1;
    let said = Said {
        route: from.zip(to).filter(|(from, to)| {
            from + 1 < *to && one("to", *from) && one("from", 0) && has_box("from") && has_box("to")
        }),
        title: stems(&seen.place.title),
        keys,
        words,
        seen,
    };
    let mut plan = Plan::default();
    let mut at = said.start(0);
    let mut named = Vec::new();
    let mut after_set = false;
    while at < said.words.len() {
        let (step, end) = said
            .step(at, after_set)
            .or_else(|| said.loose_step(at, after_set))?;
        let next = said.start(end);
        match step {
            Found::Fill(index, text) => {
                if named.contains(&index) {
                    return None;
                }
                named.push(index);
                after_set = seen.controls[index].role != Role::Check;
                let act = act_for(&seen.controls[index], &text);
                plan.fill.extend(act.map(|act| (index, act)));
                at = next;
            }
            found => {
                match found {
                    Found::Press(index) => plan.press = Some((index, Act::Press)),
                    Found::Search(index, text, button) => {
                        if named.contains(&index) {
                            return None;
                        }
                        let act = act_for(&seen.controls[index], &text);
                        plan.fill.extend(act.map(|act| (index, act)));
                        plan.press = button.map(|button| (button, Act::Press));
                    }
                    _ => plan.scroll = true,
                }
                let rest = said.words[next..].join(" ");
                let verb = said.keys.get(next).map(String::as_str);
                if verb.is_some_and(|verb| !VERBS.contains(&verb)) && read(&rest, seen).is_none() {
                    return None;
                }
                plan.last = verb.is_none();
                return Some((plan, rest));
            }
        }
    }
    plan.last = true;
    (!named.is_empty()).then(|| (plan, String::new()))
}

enum Found {
    Fill(usize, String),
    Press(usize),
    /// The words for a search box, and the button next to it.
    Search(usize, String, Option<usize>),
    Scroll,
}

struct Said<'a> {
    words: Vec<&'a str>,
    /// The same words in lowercase, without punctuation.
    keys: Vec<String>,
    /// Of the window.
    title: Vec<String>,
    /// Where "from" and "to" are, when the window has a box for each.
    route: Option<(usize, usize)>,
    seen: &'a Seen,
}

impl Said<'_> {
    fn is(&self, at: usize, phrase: &str) -> bool {
        phrase
            .split(' ')
            .enumerate()
            .all(|(index, word)| self.keys.get(at + index).is_some_and(|key| key == word))
    }

    /// The first word from here on that says what is wanted.
    fn start(&self, mut at: usize) -> usize {
        while let Some(polite) = POLITE.iter().find(|polite| self.is(at, polite)) {
            at += polite.split(' ').count();
        }
        at
    }

    /// A step can end before this word.
    fn ends(&self, at: usize) -> bool {
        at == self.words.len()
            || self.is(at, "and")
            || self.is(at, "then")
            || self.route.is_some_and(|(from, to)| at == from || at == to)
            || (at > 0 && self.words[at - 1].ends_with([',', ';', '.', '!', '?']))
    }

    /// Where the step that `at` is in ends, taken as short as it can be.
    fn end(&self, at: usize) -> usize {
        (at + 1..=self.words.len())
            .find(|end| self.ends(*end))
            .unwrap_or(self.words.len())
    }

    fn text(&self, from: usize, to: usize) -> Option<String> {
        let text = self.words.get(from..to)?.join(" ");
        let text = text.trim_matches(|c: char| ".,;:!?\"“”".contains(c));
        (!plain(text).is_empty()).then(|| text.to_string())
    }

    /// The only control with this name.
    fn named(&self, from: usize, to: usize, roles: &[Role]) -> Option<usize> {
        let from = from + usize::from(self.is(from, "the"));
        let kind = to > from + 1 && KINDS.contains(&self.keys[to - 1].as_str());
        [Some(to), kind.then(|| to - 1)]
            .into_iter()
            .flatten()
            .filter(|to| *to > from)
            .find_map(|to| {
                let name = self.keys[from..to].join(" ");
                let mut same = self
                    .seen
                    .controls
                    .iter()
                    .enumerate()
                    .filter(|(_, control)| {
                        roles.contains(&control.role) && same_words(&control.name, &name)
                    })
                    .map(|(index, _)| index);
                same.next().filter(|_| same.next().is_none())
            })
    }

    fn filled(&self, index: usize, text: String) -> Option<Found> {
        let control = &self.seen.controls[index];
        let text = match control.role {
            Role::Check => ["on", "off"]
                .into_iter()
                .find(|state| same_words(state, &text))?
                .to_string(),
            Role::List if !control.options.is_empty() => {
                let mut same = control
                    .options
                    .iter()
                    .filter(|option| same_words(option, &text));
                same.next().filter(|_| same.next().is_none())?.clone()
            }
            _ => text,
        };
        Some(Found::Fill(index, text))
    }

    /// "Title to lunch with Sam", "repeat with every week".
    fn name_then_text(&self, at: usize, between: &str) -> Option<(Found, usize)> {
        let end = self.end(at);
        (at + 1..end)
            .filter(|middle| self.is(*middle, between))
            .find_map(|middle| {
                let index = self.named(at, middle, FILLED)?;
                Some((self.filled(index, self.text(middle + 1, end)?)?, end))
            })
    }

    /// "Lunch with Sam into the title", "every week for repeat".
    fn text_then_name(
        &self,
        at: usize,
        between: &[&str],
        roles: &[Role],
    ) -> Option<(Found, usize)> {
        let end = self.end(at);
        (at + 1..end)
            .rev()
            .filter(|middle| between.contains(&self.keys[*middle].as_str()))
            .find_map(|middle| {
                let index = self.named(middle + 1, end, roles)?;
                Some((self.filled(index, self.text(at, middle)?)?, end))
            })
    }

    /// Names can have an "and" in them: "Save and close" goes before "Save".
    fn press(&self, at: usize) -> Option<(Found, usize)> {
        (at + 1..=self.words.len())
            .rev()
            .filter(|end| self.ends(*end))
            .find_map(|end| Some((Found::Press(self.named(at, end, PRESSED)?), end)))
    }

    fn switch(&self, from: usize, to: usize, state: &str) -> Option<Found> {
        let index = self.named(from, to, &[Role::Check])?;
        self.filled(index, state.into())
    }

    fn step(&self, at: usize, after_set: bool) -> Option<(Found, usize)> {
        let end = self.end(at);
        let next = at + 1;
        match self.keys[at].as_str() {
            "scroll" if self.is(next, "down") && end == at + 2 && self.seen.can_scroll => {
                Some((Found::Scroll, end))
            }
            "set" | "change" => self.name_then_text(next, "to"),
            "fill" => {
                let next = next + usize::from(self.is(next, "in"));
                self.name_then_text(next, "with")
            }
            "put" | "type" | "write" | "enter" => {
                self.text_then_name(next, &["in", "into"], &[Role::TextBox])
            }
            "turn" | "switch" => ["on", "off"].into_iter().find_map(|state| {
                let found = if self.is(next, state) {
                    self.switch(at + 2, end, state)
                } else if self.is(end - 1, state) {
                    self.switch(next, end - 1, state)
                } else {
                    None
                };
                Some((found?, end))
            }),
            "check" | "tick" | "enable" => Some((self.switch(next, end, "on")?, end)),
            "uncheck" | "untick" | "disable" => Some((self.switch(next, end, "off")?, end)),
            "choose" | "pick" | "select" => self
                .text_then_name(next, &["for", "in", "from"], &[Role::List])
                .or_else(|| self.press(next)),
            "press" | "click" | "tap" | "hit" | "push" | "open" => self
                .press(next)
                .or_else(|| self.is(next, "on").then(|| self.press(at + 2))?),
            "go" if self.is(next, "to") => self.press(at + 2),
            // "Set the title to lunch and the place to garden cafe."
            _ if after_set => self.name_then_text(at, "to"),
            _ => None,
        }
    }

    /// The same with other words: what is left of them has to be explained by
    /// the control, by its window or by how people speak.
    fn loose_step(&self, at: usize, after_set: bool) -> Option<(Found, usize)> {
        let end = self.end(at);
        if let Some(found) = self.slide(at, end) {
            return Some((found, end));
        }
        if self.is(at, "add") {
            if let Some(found) = self.search(at, end) {
                return Some((found, end));
            }
        }
        let told = self.box_then_text(at, end);
        if let Some((found, true)) = told {
            return Some((found, end));
        }
        let meant = (at + 1..=self.words.len())
            .rev()
            .filter(|end| self.ends(*end))
            .find_map(|end| Some((self.meant(at, end)?, end)));
        match (told, meant) {
            (Some(_), Some(_)) => None,
            (Some((found, _)), None) => Some((found, end)),
            (None, Some(found)) => Some(found),
            (None, None) => self
                .text_then_box(at, end, after_set)
                .or_else(|| self.search(at, end))
                .map(|found| (found, end)),
        }
    }

    /// "Set the brightness to 40", "volume up", "turn the size down by 5".
    fn slide(&self, at: usize, end: usize) -> Option<Found> {
        let said = stems(&self.keys[at..end].join(" "));
        let mut meant = self.seen.controls.iter().enumerate().filter(|(_, one)| {
            let name = stems(bare(&one.name));
            matches!(one.role, Role::Slider { .. })
                && !name.is_empty()
                && name
                    .iter()
                    .all(|word| said.contains(word) || among(word, &[QUIET]))
        });
        let (index, control) = meant.next().filter(|_| meant.next().is_none())?;
        let Role::Slider { low, high } = control.role else {
            return None;
        };
        let name = stems(bare(&control.name));
        let mut numbers = Vec::new();
        let (mut up, mut down, mut ends) = (false, false, Vec::new());
        for word in said.iter().filter(|word| !name.contains(word)) {
            if is_number(word) {
                numbers.push(word.parse::<i32>().ok()?);
            } else if among(word, &[TO_RAISE]) {
                up = true;
            } else if among(word, &[TO_LOWER]) {
                down = true;
            } else if among(word, &[HIGHEST]) {
                ends.push(high);
            } else if among(word, &[LOWEST]) {
                ends.push(low);
            } else if !among(word, &[AROUND, TO_PICK, TO_SLIDE]) {
                return None;
            }
        }
        let now = control.value.parse::<i32>().ok()?;
        let by = (at..end).any(|word| self.is(word, "by"));
        // A share of a slider that counts something else: "80 percent".
        let share = (low, high) != (0, 100)
            && self.words[at..end]
                .iter()
                .any(|word| word.contains('%') || plain(word) == "percent");
        let place = match (numbers.as_slice(), ends.as_slice(), up, down) {
            ([], [place], ..) => *place,
            ([_], [], ..) if share => return None,
            ([step], [], true, false) if by => now.saturating_add(*step).min(high),
            ([step], [], false, true) if by => now.saturating_sub(*step).max(low),
            ([place], [], ..) if !by && !(up && down) => *place,
            // Nothing says how far.
            ([], [], true, false) => now.saturating_add(((high - low) / 10).max(1)).min(high),
            ([], [], false, true) => now.saturating_sub(((high - low) / 10).max(1)).max(low),
            _ => return None,
        };
        (low..=high)
            .contains(&place)
            .then(|| Found::Fill(index, place.to_string()))
    }

    /// The only text box that can be meant by these words.
    fn text_box(&self, from: usize, to: usize) -> Option<usize> {
        if let Some(index) = self.named(from, to, &[Role::TextBox]) {
            return Some(index);
        }
        let said: Vec<String> = stems(&self.keys[from..to].join(" "))
            .into_iter()
            .filter(|word| !among(word, &[&["the", "my", "your", "a", "box", "field"]]))
            .collect();
        let boxes = self.seen.controls.iter().enumerate();
        let mut same = boxes.filter(|(_, control)| {
            let name = stems(bare(&control.name));
            control.role == Role::TextBox
                && !said.is_empty()
                && said.iter().all(|word| name.contains(word))
                && name
                    .iter()
                    .all(|word| said.contains(word) || among(word, &[LEFT_OUT]))
        });
        let (index, _) = same.next()?;
        same.next().is_none().then_some(index)
    }

    /// Where the name of the text box that starts here ends.
    fn after_box(&self, from: usize, end: usize) -> Option<usize> {
        (from + 1..end.min(from + 7))
            .rev()
            .filter(|to| !["the", "a", "an"].contains(&&*self.keys[to - 1]))
            .find(|to| self.text_box(from, *to).is_some())
    }

    /// "My last name is Lind", "place: garden cafe", "subject holiday plans",
    /// and whether a word or a colon stands between the two.
    fn box_then_text(&self, at: usize, end: usize) -> Option<(Found, bool)> {
        const BEFORE: &[&str] = &[
            "set", "change", "make", "fill", "in", "put", "enter", "the", "my", "i", "want",
            "need", "would", "like", "id", "have", "let",
        ];
        for call in ["call it", "name it", "call this", "name this"] {
            if self.is(at, call) {
                let boxes = self.seen.controls.iter().enumerate();
                let mut titles = boxes.filter(|(_, one)| {
                    one.role == Role::TextBox
                        && stems(bare(&one.name))
                            .iter()
                            .any(|word| among(word, &[&["title", "name"]]))
                });
                let (index, _) = titles.next().filter(|_| titles.next().is_none())?;
                return Some((self.filled(index, self.text(at + 2, end)?)?, true));
            }
        }
        let first = (at..end).find(|from| {
            let key = self.keys[*from].as_str();
            !BEFORE.contains(&key)
                || (self.text_box(*from, from + 1).is_some()
                    && (*from == at || !["to", "in"].contains(&key)))
        })?;
        if first > at + 1 && self.is(first, "to") {
            return None;
        }
        let to = self.after_box(first, end)?;
        let index = self.text_box(first, to)?;
        let said = if self.words[to - 1].ends_with(':') {
            Some(0)
        } else {
            let mut is = IS.iter().filter(|is| self.is(to, is));
            is.next().map(|is| is.split(' ').count())
        };
        if let Some(words) = said {
            return Some((self.filled(index, self.text(to + words, end)?)?, true));
        }
        let next = stem(&self.keys[to]);
        // "The subject …" is no verb, and neither is one of several names.
        let noun = to > first + 1
            || !ALSO_VERBS.contains(&self.keys[first].as_str())
            || (first > at && ["the", "my"].contains(&&*self.keys[first - 1]))
            || (0..self.words.len())
                .filter(|start| *start == 0 || self.ends(*start))
                .map(|start| self.start(start))
                .filter(|start| self.after_box(*start, self.words.len()).is_some())
                .count()
                > 1;
        let sure = noun
            && !among(&next, &[DECIDES, IS])
            && (!among(&next, &[AROUND]) || (to > first + 1 && among(&next, &[&["a", "an"]])));
        sure.then_some((self.filled(index, self.text(to, end)?)?, false))
    }

    /// "Write see you soon in the message", "enter 5 as my number", "I need two
    /// copies".
    fn text_then_box(&self, at: usize, end: usize, after_set: bool) -> Option<Found> {
        let number = (at..end).find(|word| is_number(&stem(&self.keys[*word])));
        if let Some(number) = number.filter(|number| number + 1 < end) {
            let before = &self.keys[at..number];
            if before
                .iter()
                .all(|word| among(&stem(word), &[AROUND, TO_PICK]))
            {
                let index = self.text_box(number + 1, end)?;
                return self.filled(index, stem(&self.keys[number]));
            }
        }
        let verb = ["put", "type", "write", "enter", "say", "add"].contains(&&*self.keys[at]);
        if !verb && !after_set {
            return None;
        }
        let from = at + usize::from(verb);
        (from + 1..end)
            .rev()
            .filter(|middle| {
                let word = self.keys[*middle].as_str();
                matches!(word, "in" | "into" | "as") || (word == "to" && self.is(at, "add"))
            })
            .find_map(|middle| {
                let index = self.text_box(middle + 1, end)?;
                self.filled(index, self.text(from, middle)?)
            })
    }

    /// "Look for blue mugs", "search my mail for invoices", and "add milk to
    /// the list" where a box for that has its button "Add".
    fn search(&self, at: usize, end: usize) -> Option<Found> {
        let adds = self.is(at, "add");
        let (names, buttons): (&[&str], &[&str]) = match adds {
            true => (&["add", "new"], &["add"]),
            false => (&["search", "find"], &["search", "find", "go"]),
        };
        let mut boxes = self.seen.controls.iter().enumerate().filter(|(_, one)| {
            let name = stems(&one.name);
            one.role == Role::TextBox && name.iter().any(|word| among(word, &[names]))
        });
        let (index, control) = boxes.next().filter(|_| boxes.next().is_none())?;
        let place = |word: &String| {
            let word = stem(word);
            stems(&control.name).contains(&word)
                || self.title.contains(&word)
                || among(&word, &[AROUND])
        };
        let mut from = match self.keys[at].as_str() {
            "find" => at + 1,
            // "Add a task called …"
            "add" => {
                (at + 1..end)
                    .find(|word| self.is(*word, "called"))
                    .filter(|word| self.keys[at + 1..*word].iter().all(place))
                    .unwrap_or(at)
                    + 1
            }
            "search" | "look" => {
                let word = (at + 1..end).find(|word| self.is(*word, "for"))?;
                self.keys[at + 1..word]
                    .iter()
                    .all(place)
                    .then_some(word + 1)?
            }
            _ => return None,
        };
        while from < end && ["the", "my", "a", "an", "some"].contains(&&*self.keys[from]) {
            from += 1;
        }
        let to = (from + 1..end)
            .find(|to| {
                let word = self.keys[*to].as_str();
                (matches!(word, "in" | "on") || (adds && word == "to"))
                    && self.keys[to + 1..end].iter().all(place)
            })
            .unwrap_or(end);
        let button = buttons.iter().find_map(|name| {
            let controls = &self.seen.controls;
            controls
                .iter()
                .position(|one| one.role == Role::Button && plain(&one.name) == *name)
        });
        (button.is_some() || !adds).then_some(Found::Search(index, self.text(from, to)?, button))
    }

    /// The only control, or option of a list, that explains every word.
    fn meant(&self, from: usize, to: usize) -> Option<Found> {
        let text = self.keys[from..to].join(" ");
        // "Tick off" is not "off".
        let text = text
            .replace("tick off", "tick")
            .replace("check off", "check");
        let said = stems(&text);
        let first = said
            .iter()
            .position(|word| !among(word, &[AROUND, TO_PICK, TO_TICK, TO_OPEN]))
            .unwrap_or(said.len());
        let spoken = |place: usize, word: &String, verbs: &[&[&str]]| {
            among(word, &[AROUND, THINGS])
                || among(word, verbs)
                || (place > 0
                    && place >= first
                    && self.title.contains(word)
                    && !among(word, &[DECIDES]))
        };
        // Whole names, and names of which only a part was said.
        let mut whole: Vec<(Found, bool)> = Vec::new();
        let mut part = Vec::new();
        for (index, control) in self.seen.controls.iter().enumerate() {
            let name = stems(bare(&control.name));
            let left = |known: &[String]| -> Vec<(usize, &String)> {
                let words = said.iter().enumerate();
                words.filter(|(_, word)| !known.contains(word)).collect()
            };
            let missing: Vec<&String> = name
                .iter()
                .filter(|word| !said.contains(word))
                .filter(|word| !among(word, &[QUIET]))
                .collect();
            match control.role {
                Role::TextBox => {}
                Role::List => {
                    for option in &control.options {
                        let words = stems(option);
                        let named = said
                            .iter()
                            .any(|word| name.contains(word) && !among(word, &[AROUND]));
                        let clear = named || !words.iter().all(|word| is_number(word));
                        let known = [&words[..], &name[..]].concat();
                        if clear
                            && words.iter().all(|word| said.contains(word))
                            && left(&known)
                                .iter()
                                .all(|(place, word)| spoken(*place, word, &[TO_PICK]))
                        {
                            whole.push((Found::Fill(index, option.clone()), named));
                        }
                    }
                }
                Role::Check => {
                    let left = left(&name);
                    let known = |(place, word): &(usize, &String)| {
                        spoken(*place, word, &[TO_TICK, TO_UNTICK])
                    };
                    let off = left.iter().filter(|(_, word)| among(word, &[TO_UNTICK]));
                    let state = match off.count() {
                        0 => "on",
                        1 => "off",
                        _ => continue,
                    };
                    if missing.is_empty() && left.iter().all(known) {
                        let exact = same_words(&control.name, &text);
                        whole.push((Found::Fill(index, state.into()), exact));
                    }
                }
                role => {
                    let is_button = matches!(role, Role::Button | Role::MenuItem | Role::Radio);
                    let starts: &[&str] = if is_button { TO_START } else { &[] };
                    let left = left(&name);
                    let explained = left.iter().all(|(place, word)| {
                        spoken(*place, word, &[TO_OPEN, starts])
                            // "The red one."
                            || (!is_button && place + 1 == said.len() && self.is(to - 1, "one"))
                    });
                    let shared = name.iter().any(|word| {
                        said.contains(word) && !is_number(word) && !among(word, &[AROUND, THINGS])
                    });
                    if !explained || !(shared || missing.is_empty()) {
                        continue;
                    }
                    if missing.is_empty() {
                        let exact = same_words(&control.name, &text);
                        whole.push((Found::Press(index), exact));
                    } else {
                        let clear =
                            !is_button || missing.iter().all(|word| self.title.contains(word));
                        part.push(clear.then_some(Found::Press(index)));
                    }
                }
            }
        }
        if whole.len() > 1 {
            whole.retain(|(_, sure)| *sure);
        }
        match (whole.len(), part.len()) {
            (1, _) => whole.pop().map(|(found, _)| found),
            (0, 1) => part.pop()?,
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::rules::Control;
    use super::*;

    fn window() -> Seen {
        let control = |role, name: &str, value: &str, options: &[&str]| Control {
            role,
            name: name.into(),
            value: value.into(),
            options: options.iter().map(|option| option.to_string()).collect(),
            on: false,
            number: false,
        };
        Seen {
            controls: vec![
                control(Role::TextBox, "Title:", "", &[]),
                control(Role::TextBox, "Place", "Office", &[]),
                control(Role::Check, "All day", "", &[]),
                control(Role::List, "Repeat", "Never", &["Never", "Every week"]),
                control(Role::Button, "&Save", "", &[]),
                control(Role::Button, "Save and close", "", &[]),
                control(Role::Button, "Remove", "", &[]),
                control(Role::Button, "Remove", "", &[]),
                control(Role::List, "Calendar", "Home", &[]),
            ],
            can_scroll: true,
            ..Seen::default()
        }
    }

    fn plan(fill: Vec<(usize, Act)>, press: Option<usize>, last: bool) -> Plan {
        Plan {
            fill,
            press: press.map(|index| (index, Act::Press)),
            scroll: false,
            last,
        }
    }

    fn write(index: usize, text: &str) -> (usize, Act) {
        (index, Act::Write(text.into()))
    }

    fn pick(index: usize, text: &str) -> (usize, Act) {
        (index, Act::Pick(text.into()))
    }

    #[test]
    fn plain_requests_need_no_model() {
        let window = window();
        let whole = |request: &str| {
            let (plan, rest) = read(request, &window).unwrap_or_else(|| panic!("{request}"));
            assert!(plan.last && rest.is_empty(), "{request}");
            plan
        };
        assert_eq!(
            whole("Set the title to lunch with Sam and turn on all day."),
            plan(
                vec![write(0, "lunch with Sam"), (2, Act::Press)],
                None,
                true
            )
        );
        assert_eq!(
            whole("Please set the title to tea, the place to Garden Cafe, and then press save."),
            plan(
                vec![write(0, "tea"), write(1, "Garden Cafe")],
                Some(4),
                true
            )
        );
        assert_eq!(
            whole(
                "Type lunch in town into the title box, switch all day on, press the save button"
            ),
            plan(
                vec![write(0, "lunch in town"), (2, Act::Press)],
                Some(4),
                true
            )
        );
        for request in [
            "Set repeat to every week",
            "choose every week for repeat please",
            "Can you change the repeat list to every week?",
        ] {
            assert_eq!(
                whole(request),
                plan(vec![pick(3, "Every week")], None, true)
            );
        }
        assert_eq!(
            whole("set calendar to work"),
            plan(vec![pick(8, "work")], None, true)
        );
        assert_eq!(
            whole("click on save and close").press,
            Some((5, Act::Press))
        );
        assert!(whole("scroll down").scroll);
        // It is so already.
        assert_eq!(whole("turn off all day"), plan(vec![], None, true));
    }

    #[test]
    fn what_follows_a_press_waits_for_the_window_after_it() {
        let (first, rest) = read("press save and set the name to Ann", &window()).unwrap();
        assert_eq!(first, plan(vec![], Some(4), false));
        assert_eq!(rest, "set the name to Ann");
    }

    /// `windows.txt`: its windows, each with its requests, whether those were
    /// looked at while this file was written, and what has to happen.
    fn windows() -> Vec<(Seen, Vec<(bool, &'static str, &'static str)>)> {
        let mut windows: Vec<(Seen, Vec<_>)> = Vec::new();
        for line in include_str!("windows.txt").lines() {
            if let Some(title) = line.strip_prefix("== ") {
                let mut seen = Seen::default();
                seen.place.title = title.into();
                windows.push((seen, Vec::new()));
                continue;
            }
            let Some((seen, requests)) = windows.last_mut() else {
                continue;
            };
            if let Some((request, wanted)) = line.split_once(" => ") {
                requests.push((request.starts_with('?'), &request[2..], wanted));
            } else if let Some((role, name)) = line.split_once(" | ") {
                let role = match role {
                    "button" => Role::Button,
                    "link" => Role::Link,
                    "tab" => Role::Tab,
                    "list item" => Role::Item,
                    "menu" => Role::MenuItem,
                    "radio" => Role::Radio,
                    "tick" => Role::Check,
                    "list" => Role::List,
                    "text box" => Role::TextBox,
                    _ => panic!("{line}"),
                };
                let (name, value) = name.split_once(" = ").unwrap_or((name, ""));
                let (name, options) = match role {
                    Role::List => name.rsplit_once(": ").unwrap(),
                    _ => (name, ""),
                };
                let options = options.split(", ").filter(|option| !option.is_empty());
                seen.controls.push(Control {
                    role,
                    name: name.into(),
                    value: match options.clone().find_map(|option| option.strip_prefix('*')) {
                        Some(picked) => picked.into(),
                        None if role == Role::TextBox => value.into(),
                        None => String::new(),
                    },
                    options: options.map(|option| option.replace('*', "")).collect(),
                    on: value == "on",
                    number: false,
                });
            }
        }
        windows
    }

    fn acts_of(wanted: &str, seen: &Seen) -> Vec<(usize, String)> {
        let mut acts: Vec<(usize, String)> = wanted
            .split(" ; ")
            .filter(|one| *one != "-")
            .filter_map(|one| {
                let (number, text) = one.split_once('=').unwrap_or((one, ""));
                let index = number.parse::<usize>().unwrap() - 1;
                let act = match text {
                    "" => Some(Act::Press),
                    text => act_for(&seen.controls[index], text),
                };
                Some((index, format!("{:?}", act?).to_lowercase()))
            })
            .collect();
        acts.sort();
        acts
    }

    /// Never wrong matters more than how many it reads: the model does the rest.
    #[test]
    fn it_reads_what_people_say_in_many_windows() {
        let (mut right, mut all) = ([0, 0], [0, 0]);
        let mut wrong = Vec::new();
        for (seen, requests) in windows() {
            for (known, request, wanted) in requests {
                all[usize::from(known)] += 1;
                let mut acts = Vec::new();
                let mut left = request.to_string();
                while let Some((plan, rest)) = read(&left, &seen).filter(|_| !left.is_empty()) {
                    let steps = plan.fill.into_iter().chain(plan.press);
                    acts.extend(steps.map(|(at, act)| (at, format!("{act:?}").to_lowercase())));
                    left = rest;
                }
                acts.sort();
                let wanted = acts_of(wanted, &seen);
                if left.is_empty() && acts == wanted {
                    right[usize::from(known)] += 1;
                } else if left.is_empty() || acts.iter().any(|act| !wanted.contains(act)) {
                    wrong.push(format!("{request}: {acts:?}, not {wanted:?}"));
                } else {
                    println!("{} {request}", if known { '?' } else { '!' });
                }
            }
        }
        println!("right: {right:?} of {all:?} (unseen, seen)");
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// Lists that only tell their options once they are opened.
    #[test]
    fn closed_lists_are_opened_when_the_request_is_about_them() {
        let (mut right, mut all) = (0, 0);
        let mut wrong = Vec::new();
        for (open, requests) in windows() {
            let mut closed = open.clone();
            for control in &mut closed.controls {
                control.options.clear();
            }
            if closed.controls == open.controls {
                continue;
            }
            for (_, request, wanted) in requests {
                let mut seen = closed.clone();
                let mut found = read(request, &seen);
                if found.is_none() {
                    for index in lists_to_open(request, &seen) {
                        seen.controls[index].options = open.controls[index].options.clone();
                    }
                    found = read(request, &seen);
                }
                let wanted = acts_of(wanted, &open);
                all += 1;
                let Some((plan, _)) = found else {
                    println!("closed: {request}");
                    continue;
                };
                right += 1;
                for (at, act) in plan.fill.into_iter().chain(plan.press) {
                    let act = (at, format!("{act:?}").to_lowercase());
                    if !wanted.contains(&act) {
                        wrong.push(format!("{request}: {act:?}, not {wanted:?}"));
                    }
                }
            }
        }
        println!("closed lists: {right} of {all}");
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn a_slider_goes_where_it_is_told() {
        let slider = |name: &str, low, high, value: &str| Control {
            role: Role::Slider { low, high },
            name: name.into(),
            value: value.into(),
            options: Vec::new(),
            on: false,
            number: false,
        };
        let seen = Seen {
            controls: vec![
                slider("Brightness", 0, 100, "70"),
                slider("Text size", 8, 32, "12"),
                slider("System volume", 0, 100, "95"),
            ],
            ..Seen::default()
        };
        for (request, index, place) in [
            ("Set the brightness to 40.", 0, 40),
            ("brightness 40%", 0, 40),
            ("Turn the brightness down to 25 percent", 0, 25),
            ("turn down the brightness", 0, 60),
            ("Lower the brightness by 5", 0, 65),
            ("make the text size bigger", 1, 14),
            ("text size to maximum", 1, 32),
            ("Turn the system volume up", 2, 100),
            ("Can you set the system volume to three?", 2, 3),
        ] {
            let (plan, rest) = read(request, &seen).unwrap_or_else(|| panic!("{request}"));
            assert_eq!(plan.fill, [(index, Act::Slide(place))], "{request}");
            assert!(plan.last && rest.is_empty(), "{request}");
        }
        for request in [
            "Set the brightness to 140",
            "text size to 50 percent",
            "brightness up and down",
            "set the brightness to 40 or 50",
            "don't turn the brightness up",
            "what is the brightness",
            "volume in the kitchen up",
        ] {
            assert_eq!(read(request, &seen), None, "{request}");
        }
        let (plan, _) = read("brightness to 30 and text size to 20", &seen).unwrap();
        assert_eq!(plan.fill, [(0, Act::Slide(30)), (1, Act::Slide(20))]);
    }

    #[test]
    fn numbers_are_written_in_digits() {
        for (said, written) in [
            (
                "Set the brightness to forty and the guests to five.",
                "Set the brightness to 40 and the guests to five.",
            ),
            ("volume forty-five, please", "volume 45, please"),
            ("Twenty five", "25"),
            ("forty, five", "40, five"),
            ("a hundred and ten percent", "110 percent"),
            ("call it Twenty One Pilots", "call it Twenty One Pilots"),
            ("the twenty fifth of May", "the twenty fifth of May"),
            ("the twenty-fifth", "the twenty-fifth"),
            ("40 five", "40 five"),
            ("half past three", "half past three"),
            ("", ""),
        ] {
            assert_eq!(in_digits(said), written);
        }
        assert_eq!(only_number("five people"), Some("5".into()));
        assert_eq!(only_number("5 or 6"), None);
    }

    #[test]
    fn a_date_box_is_never_guessed_at() {
        let mut seen = window();
        seen.dates = vec!["Date".into(), "Start time (optional)".into()];
        for request in [
            "Set the date to January 5",
            "date January 5, and the start time to half past 3",
            "make the start time 3",
        ] {
            assert_eq!(read(request, &seen), None, "{request}");
            assert!(names_a_date(request, &seen), "{request}");
        }
        assert!(!names_a_date("update the title", &seen));
        // What comes before it is still filled in.
        let (plan, rest) =
            read("Set the title to lunch, set the date to January 5", &seen).unwrap_or_default();
        assert!(plan.press.is_none() && (rest.is_empty() || names_a_date(&rest, &seen)));
    }

    #[test]
    fn putting_it_back_is_said_in_a_few_ways() {
        for request in [
            "Undo that.",
            "Please put it back",
            "undo everything, please",
        ] {
            assert!(asks_to_put_back(request), "{request}");
        }
        for request in ["undo the bold", "put the title back to lunch", "back", ""] {
            assert!(!asks_to_put_back(request), "{request}");
        }
    }

    #[test]
    fn a_no_and_a_question_press_nothing() {
        for request in ["is all day on?", "Are you sure"] {
            let (plan, rest) = read(request, &window()).unwrap();
            // Not `last`, which would say that it is so already.
            assert!(plan == Plan::default() && rest.is_empty(), "{request}");
        }
        for request in ["Don't save it yet.", "do not send this", "Never mind!"] {
            assert!(says_not_to(request), "{request}");
        }
        for request in [
            "don't save, cancel",
            "don't save but close it",
            "save it",
            "do it",
        ] {
            assert!(!says_not_to(request), "{request}");
        }
    }

    #[test]
    fn anything_unsure_is_left_to_the_model() {
        for request in [
            "",
            "please",
            "add lunch with Sam every week",
            // No such control, or two of them.
            "set the colour to red",
            "press remove",
            "turn on save",
            // No such option.
            "set repeat to every day",
            // Is "invite Bob" a part of the title?
            "set the title to lunch with Sam and invite Bob",
            "set the title to bread and butter",
            "press save and Bob",
            "set the title to tea and set the title to lunch",
            "don't press save",
            "turn on all day tomorrow",
        ] {
            assert_eq!(read(request, &window()), None, "{request}");
        }
    }
}
