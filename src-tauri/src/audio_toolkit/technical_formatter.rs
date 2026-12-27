//! Context-aware technical and shortcut formatting for dictation.
//!
//! Converts spoken technical patterns into canonical developer syntax:
//! - Keyboard shortcuts (e.g. "left alt space" -> "Left Alt + Space", "ctrl c" -> "Ctrl + C")
//! - Casing commands (e.g. "camel case user id" -> "userId", "snake case api key" -> "api_key")
//! - CLI flags and arguments (e.g. "double dash rebase" -> "--rebase", "minus m" -> "-m",
//!   and the recognizer's glued "git commit-m" -> "git commit -m")
//! - Technical symbols and operators (e.g. "fat arrow" -> "=>", "double equals" -> "==")
//! - Web domains & file extensions (e.g. "google dot com" -> "google.com",
//!   "schema dot json" -> "schema.json")
//! - Email addresses and web paths (e.g. "priya at gmail dot com" -> "priya@gmail.com",
//!   "example dot com slash docs" -> "example.com/docs")
//! - Technical terminology capitalization (e.g. "github" -> "GitHub", "oauth" -> "OAuth")
//! - Spoken punctuation & layout (e.g. "new line" -> "\n", "new paragraph", "bullet point" -> "- ",
//!   "open paren" -> "(")

use once_cell::sync::Lazy;
use regex::{Captures, Match, Regex};

static SHORTCUT_REGEX: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"(?i)\b(?:(left|right)\s+)?(ctrl|control|alt|shift|cmd|command|option|opt|super|win|windows|meta)(?:\s*(?:\+|\bplus\b)\s*|\s+)(?:(?:(left|right)\s+)?(ctrl|control|alt|shift|cmd|command|option|opt|super|win|windows|meta)(?:\s*(?:\+|\bplus\b)\s*|\s+))?(?:(?:(left|right)\s+)?(ctrl|control|alt|shift|cmd|command|option|opt|super|win|windows|meta)(?:\s*(?:\+|\bplus\b)\s*|\s+))?(space|enter|return|tab|backspace|delete|del|escape|esc|insert|home|end|page\s*up|page\s*down|up\s*arrow|down\s*arrow|left\s*arrow|right\s*arrow|arrow\s*up|arrow\s*down|arrow\s*left|arrow\s*right|f\s*(?:1[0-2]|[1-9])|[a-z0-9])\b",
    )
    .unwrap()
});

/// A shortcut the recognizer wrote as one word: "Ctrl-Shift-P", "CtrlShift-P".
static JOINED_SHORTCUT_REGEX: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"(?i)\b((?:(?:ctrl|control|alt|shift|cmd|command|option|windows|win)-?)+)-(space|enter|tab|backspace|delete|del|escape|esc|insert|home|end|f(?:1[0-2]|[1-9])|[a-z0-9])\b",
    )
    .unwrap()
});

static JOINED_MODIFIER_REGEX: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)ctrl|control|alt|shift|cmd|command|option|windows|win").unwrap());

static CASING_CMD_REGEX: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"(?i)\b(camel\s*case|snake\s*case|kebab\s*case|dash\s*case|constant\s*case|upper\s*snake\s*case|screaming\s*snake\s*case|pascal\s*case|dot\s*case)\b",
    )
    .unwrap()
});

static CLI_DOUBLE_DASH_REGEX: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)\b(?:double\s*dash|dash\s*dash)\s+([a-zA-Z0-9_\-]+)\b").unwrap());

static CLI_SINGLE_DASH_REGEX: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)\b(?:minus|dash)\s+([a-zA-Z]{1,4})\b").unwrap());

/// A flag the recognizer glued to its command: "git commit-m", "npm install-g".
static GLUED_FLAG_REGEX: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"\b([A-Za-z]{2,})-([a-zA-Z]{1,3})\b").unwrap());

/// "ls dash la" as both recognizers hear it, "ls-law" (lab F122): `ls` has no
/// "-law" listing, so after `ls` it is the common "-la".
static LS_LAW_REGEX: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"\b(?P<ls>[Ll][Ss])(?:\s*-|\s+(?i:dash|minus)\s+)(?i:law)\b").unwrap()
});

/// Command-line programs whose name earlier in a sentence makes a glued
/// "commit-m" a command and a flag.
const CLI_TOOLS: &[&str] = &[
    "git", "npm", "npx", "pnpm", "yarn", "pip", "pip3", "cargo", "docker", "kubectl", "gh", "ls",
    "grep", "rg", "curl", "wget", "ssh", "scp", "tar", "rm", "cp", "mv", "mkdir", "chmod",
    "python", "python3", "node", "brew", "sudo", "rustc", "uv",
];

/// Subcommands a glued flag follows ("push-f", "install-g").
const CLI_SUBCOMMANDS: &[&str] = &[
    "commit",
    "push",
    "pull",
    "fetch",
    "checkout",
    "switch",
    "branch",
    "merge",
    "rebase",
    "log",
    "diff",
    "add",
    "reset",
    "stash",
    "clone",
    "install",
    "uninstall",
    "run",
    "build",
    "test",
    "exec",
    "init",
    "publish",
    "update",
    "upgrade",
    "remove",
    "status",
    "show",
    "tag",
];

static WEB_AND_EXT_REGEX: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"(?i)\b([a-zA-Z0-9_-]+)\s+(?:dot|\.)\s*(com|org|net|io|dev|ai|app|ts|js|rs|json|md|env|toml|yaml|yml|py|html|css|sql)\b",
    )
    .unwrap()
});

/// Top-level domains the email and web-path rules accept.
const ADDRESS_TLDS: &str = "com|org|net|io|dev|ai|app|edu|gov|co|in|us|uk|me|info|biz|tech|xyz";

/// A spoken email address: "priya dot sharma at gmail dot com", Indian English
/// "nikhil at the rate gmail dot com", "sam at sign acme dot io". Parts the
/// recognizer already joined ("priya.sharma", "gmail.com", even "the
/// rategmail.com") match too.
static SPOKEN_EMAIL: Lazy<Regex> = Lazy::new(|| {
    Regex::new(&format!(
        r"(?i)\b([a-z0-9]+(?:(?:\s+(?:dot|underscore|dash|hyphen)\s+|[._-])[a-z0-9]+)*)\s+(at\s+the\s+rate(?:\s+of)?\s*|at\s+sign\s+|at\s+)([a-z0-9-]+(?:(?:\s+dot\s+|\.)[a-z0-9-]+)*(?:\s+dot\s+|\.)(?:{ADDRESS_TLDS}))\b"
    ))
    .unwrap()
});

/// Words just before an address that say it is an email ("email sales at
/// acme dot com", "contact support at ...").
const EMAIL_CUES: &[&str] = &[
    "email", "e-mail", "emails", "emailed", "mail", "address", "contact", "cc", "bcc", "write",
];

/// Words that are never an email's name part, even after a cue ("contact us
/// at acme dot com" stays a sentence).
const NOT_EMAIL_NAMES: &[&str] = &[
    "me",
    "us",
    "you",
    "him",
    "her",
    "them",
    "it",
    "this",
    "that",
    "here",
    "there",
    "home",
    "work",
    "everyone",
    "all",
    "one",
    "the",
    "a",
    "an",
    "docs",
    "demo",
    "signup",
    "login",
    "repo",
    "faq",
    "specs",
    "online",
    "website",
    "site",
    "page",
    "live",
    "available",
];

/// A web address followed by spoken path parts: "example.com slash docs"
/// (or "example.com/slash docs", as the recognizer sometimes writes it).
static SPOKEN_PATH: Lazy<Regex> = Lazy::new(|| {
    Regex::new(&format!(
        r"(?i)\b([a-z0-9-]+(?:\.[a-z0-9-]+)*\.(?:{ADDRESS_TLDS})(?:/[a-z0-9_-]+)*)(?:\s+|/)slash\s+([a-z0-9_-]+)"
    ))
    .unwrap()
});

/// A first line that greets someone ("Hi Sam", "Dear Priya", "Good morning
/// team"). The comma the recognizer writes after it before a layout command
/// stays, as a recognizer often writes a spoken "comma" itself.
static GREETING_LINE: Lazy<Regex> = Lazy::new(|| {
    let greeted = super::email_layout::GREETED;
    Regex::new(&format!(
        r"^(?:(?:Hi|Hello|Hey|Dear)\s+{greeted}|Good (?:morning|afternoon|evening)(?:,?\s+{greeted})?)$"
    ))
    .unwrap()
});

/// A spoken layout command with the punctuation the recognizer puts around it
/// ("milk, new line, call" or "Milk. New line. Call"). A comma or semicolon
/// before it goes with it; a period before it stays with the sentence.
static SPOKEN_LAYOUT: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"(?i)[ \t]*[,;]?[ \t]*\b(new\s*paragraph|new\s*line|newline|bullet\s+point|new\s+bullet)\b[.,;:!?]*",
    )
    .unwrap()
});

/// Words before a layout command that make it a noun ("the first bullet point").
const LAYOUT_NOUN_CUES: &[&str] = &[
    "first", "second", "third", "fourth", "fifth", "last", "next", "final", "previous", "new",
];

/// A call such as "getUserDetails ()" or "foo (x)" loses the space before its
/// parenthesis; prose such as "the fix (see the log)" keeps it.
static PAREN_ATTACH: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(\b[a-zA-Z0-9_]+)\s+\(([^\s()]*\))").unwrap());

static CODE_SYMBOLS: Lazy<Vec<(Regex, &'static str)>> = Lazy::new(|| {
    vec![
        (Regex::new(r"(?i)\bfat\s+arrow\b").unwrap(), "=>"),
        (
            Regex::new(r"(?i)\b(?:skinny\s+arrow|thin\s+arrow)\b").unwrap(),
            "->",
        ),
        (
            Regex::new(r"(?i)\b(?:triple\s+equals|equals\s+equals\s+equals)\b").unwrap(),
            "===",
        ),
        (
            Regex::new(r"(?i)\b(?:not\s+equals\s+equals|bang\s+double\s+equals)\b").unwrap(),
            "!==",
        ),
        (
            Regex::new(r"(?i)\b(?:double\s+equals|equals\s+equals)\b").unwrap(),
            "==",
        ),
        (
            Regex::new(r"(?i)\b(?:not\s+equals|bang\s+equals)\b").unwrap(),
            "!=",
        ),
        (
            Regex::new(r"(?i)\b(?:greater\s+than\s+equals|greater\s+than\s+or\s+equal\s+to)\b")
                .unwrap(),
            ">=",
        ),
        (
            Regex::new(r"(?i)\b(?:less\s+than\s+equals|less\s+than\s+or\s+equal\s+to)\b").unwrap(),
            "<=",
        ),
        (Regex::new(r"(?i)\bplus\s+equals\b").unwrap(), "+="),
        (Regex::new(r"(?i)\bminus\s+equals\b").unwrap(), "-="),
        (
            Regex::new(r"(?i)\s*(?:double\s+colon|colon\s+colon)\s*").unwrap(),
            "::",
        ),
        (
            Regex::new(r"(?i)\b(?:double\s+ampersand|logical\s+and)\b").unwrap(),
            "&&",
        ),
        (
            Regex::new(r"(?i)\b(?:double\s+pipe|logical\s+or)\b").unwrap(),
            "||",
        ),
        (
            Regex::new(r"(?i)\bdouble\s+question\s+mark\b").unwrap(),
            "??",
        ),
        (Regex::new(r"(?i)\bquestion\s+dot\b").unwrap(), "?."),
    ]
});

static SPOKEN_PARENS: Lazy<Vec<(Regex, &'static str)>> = Lazy::new(|| {
    vec![
        (Regex::new(r"(?i)\bopen\s+paren(?:thesis)?\b").unwrap(), "("),
        (
            Regex::new(r"(?i)\bclose\s+paren(?:thesis)?\b").unwrap(),
            ")",
        ),
        (Regex::new(r"(?i)\bopen\s+bracket\b").unwrap(), "["),
        (Regex::new(r"(?i)\bclose\s+bracket\b").unwrap(), "]"),
        (
            Regex::new(r"(?i)\bopen\s+(?:curly\s+bracket|brace)\b").unwrap(),
            "{",
        ),
        (
            Regex::new(r"(?i)\bclose\s+(?:curly\s+bracket|brace)\b").unwrap(),
            "}",
        ),
    ]
});

static CLEAN_PAREN_SPACES: Lazy<Vec<(Regex, &'static str)>> = Lazy::new(|| {
    vec![
        (Regex::new(r"\(\s+").unwrap(), "("),
        (Regex::new(r"\s+\)").unwrap(), ")"),
        (Regex::new(r"\[\s+").unwrap(), "["),
        (Regex::new(r"\s+\]").unwrap(), "]"),
        (Regex::new(r"\{\s+").unwrap(), "{"),
        (Regex::new(r"\s+\}").unwrap(), "}"),
    ]
});

/// A language or site name the recognizer wrote as two words ("type script",
/// "java script", "git hub"). After a word that picks a kind ("which type
/// script", "any java script") it stays as said.
static SPLIT_NAMES: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"(?i)\b(?:(what|which|any|each|every|one|same|other|whatever)\s+)?(type|java)\s+script\b|\bgit\s+(hub|lab)\b",
    )
    .unwrap()
});

fn join_split_names(text: &str) -> String {
    SPLIT_NAMES
        .replace_all(text, |caps: &Captures| {
            if let Some(site) = caps.get(3) {
                let site = site.as_str().to_ascii_lowercase();
                return if site == "hub" { "GitHub" } else { "GitLab" }.to_string();
            }
            if caps.get(1).is_some() {
                return caps[0].to_string();
            }
            let name = if caps[2].eq_ignore_ascii_case("type") {
                "TypeScript"
            } else {
                "JavaScript"
            };
            name.to_string()
        })
        .into_owned()
}

static TECHNICAL_TERMS: Lazy<Vec<(Regex, &'static str)>> = Lazy::new(|| {
    let terms: &[(&str, &str)] = &[
        (r"(?i)\bgithub\b", "GitHub"),
        (r"(?i)\bgitlab\b", "GitLab"),
        (r"(?i)\bjavascript\b", "JavaScript"),
        (r"(?i)\btypescript\b", "TypeScript"),
        (r"(?i)\bnode\s*js\b", "Node.js"),
        (r"(?i)\breact\s*js\b", "React"),
        (r"(?i)\bnext\s*js\b", "Next.js"),
        (r"(?i)\bvue\s*js\b", "Vue.js"),
        (r"(?i)\bpostgresql\b", "PostgreSQL"),
        (r"(?i)\bpostgres\b", "PostgreSQL"),
        (r"(?i)\bmongodb\b", "MongoDB"),
        (r"(?i)\bmongo\s*db\b", "MongoDB"),
        (r"(?i)\bgraphql\b", "GraphQL"),
        (r"(?i)\brest\s+apis\b", "REST APIs"),
        (r"(?i)\brest\s+api\b", "REST API"),
        (r"(?i)\boauth\b", "OAuth"),
        (r"(?i)\bjwts\b", "JWTs"),
        (r"(?i)\bjwt\b", "JWT"),
        (r"(?i)\bhtml\b", "HTML"),
        (r"(?i)\bcss\b", "CSS"),
        (r"(?i)\bsql\b", "SQL"),
        (r"(?i)\bnosql\b", "NoSQL"),
        (r"(?i)\bjson\b", "JSON"),
        (r"(?i)\byaml\b", "YAML"),
        (r"(?i)\btoml\b", "TOML"),
        (r"(?i)\buuids\b", "UUIDs"),
        (r"(?i)\buuid\b", "UUID"),
        (r"(?i)\bguids\b", "GUIDs"),
        (r"(?i)\bguid\b", "GUID"),
        (r"(?i)\bhttps\b", "HTTPS"),
        (r"(?i)\bhttp\b", "HTTP"),
        (r"(?i)\bgrpc\b", "gRPC"),
        (r"(?i)\bsdks\b", "SDKs"),
        (r"(?i)\bsdk\b", "SDK"),
        (r"(?i)\bapis\b", "APIs"),
        (r"(?i)\bapi\b", "API"),
        (r"(?i)\bclis\b", "CLIs"),
        (r"(?i)\bcli\b", "CLI"),
        (r"(?i)\bguis\b", "GUIs"),
        (r"(?i)\bgui\b", "GUI"),
        (r"(?i)\burls\b", "URLs"),
        (r"(?i)\burl\b", "URL"),
        (r"(?i)\buris\b", "URIs"),
        (r"\buri\b", "URI"),
        (r"(?i)\barm64\b", "ARM64"),
        (r"(?i)\bx86_64\b", "x86_64"),
        (r"(?i)\bx64\b", "x64"),
        (r"(?i)\bcpus\b", "CPUs"),
        (r"(?i)\bcpu\b", "CPU"),
        (r"(?i)\bgpus\b", "GPUs"),
        (r"(?i)\bgpu\b", "GPU"),
        (r"(?i)\bnpus\b", "NPUs"),
        (r"(?i)\bnpu\b", "NPU"),
        (r"(?i)\bdockerfiles\b", "Dockerfiles"),
        (r"(?i)\bdockerfile\b", "Dockerfile"),
        (r"(?i)\bdevops\b", "DevOps"),
        (r"(?i)\bci\s*\/\s*cd\b", "CI/CD"),
        (r"(?i)\bci\s*cd\b", "CI/CD"),
        // How the recognizers write these when spoken (lab comparison).
        (r"(?i)\bci\s+slash\s+cd\b", "CI/CD"),
        (r"(?i)\bnumpy\b", "NumPy"),
        (r"(?i)\bnumber\s?py\b", "NumPy"),
        (r"(?i)\bpytorch\b", "PyTorch"),
        (r"(?i)\bfastapi\b", "FastAPI"),
        (r"(?i)\bprs\b", "PRs"),
        (r"(?i)\bpr\b", "PR"),
    ];

    terms
        .iter()
        .map(|(pat, rep)| (Regex::new(pat).unwrap(), *rep))
        .collect()
});

/// Words that make what follows a noun phrase ("the new line", "a minus sign").
const DETERMINERS: &[&str] = &[
    "a", "an", "the", "this", "that", "these", "those", "each", "every", "another", "any", "some",
    "no", "one", "our", "my", "your", "their", "its", "his", "her",
];

/// Words that open a word of their own before ".com" ("or .net or .com").
const NOT_A_HOST: &[&str] = &[
    "or", "and", "with", "for", "to", "of", "as", "is", "like", "use", "from", "in", "than", "not",
];

/// Words in a sentence that make "ram" memory, not the animal or the verb.
static MEMORY_TALK: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"(?i)\b(?:\d+\s*(?:gb|mb)|gb|gigs?|gigabytes?|megabytes?|memory|cpu|gpu|disk|ssd|storage|laptop|desktop|server|computer|pc|machine|phone|swap|docker|browser|chrome|(?:more|much|enough|less|extra) ram|ram (?:usage|limit|stick|sticks|upgrade))\b",
    )
    .unwrap()
});
static RAM: Lazy<Regex> = Lazy::new(|| Regex::new(r"\bram\b").unwrap());

/// Words that make a following "logical" an adjective ("it is logical and simple").
const DESCRIPTIVE_CUES: &[&str] = &[
    "is",
    "are",
    "was",
    "were",
    "be",
    "being",
    "been",
    "it's",
    "that's",
    "seems",
    "seem",
    "sounds",
    "sound",
    "looks",
    "look",
    "more",
    "most",
    "very",
    "so",
    "quite",
    "both",
    "perfectly",
    "too",
    "and",
    "clear",
    "completely",
    "entirely",
    "totally",
    "only",
];

/// The word before byte `at`, lowercased without surrounding punctuation. Empty after punctuation
/// that ends a phrase, so the previous phrase never counts as context.
fn previous_word(text: &str, at: usize) -> String {
    match text[..at].split_whitespace().next_back() {
        Some(word) if !word.ends_with(['.', '!', '?', ';', ':', ',']) => word
            .trim_matches(|c: char| c.is_ascii_punctuation())
            .to_ascii_lowercase(),
        _ => String::new(),
    }
}

/// The word after byte `at`, lowercased without trailing punctuation.
fn next_word(text: &str, at: usize) -> String {
    text[at..]
        .split_whitespace()
        .next()
        .map(|word| {
            word.trim_end_matches(|c: char| c.is_ascii_punctuation())
                .to_ascii_lowercase()
        })
        .unwrap_or_default()
}

/// Replaces every match except those `keep` says are ordinary prose.
fn replace_unless(
    text: &str,
    pattern: &Regex,
    replacement: &str,
    keep: impl Fn(&str, &Match) -> bool,
) -> String {
    let mut result = String::with_capacity(text.len());
    let mut last_end = 0;
    for m in pattern.find_iter(text) {
        if keep(text, &m) {
            continue;
        }
        result.push_str(&text[last_end..m.start()]);
        result.push_str(replacement);
        last_end = m.end();
    }
    result.push_str(&text[last_end..]);
    result
}

/// Modifier names that are also everyday words ("option B", "Windows 8", "the shift I worked").
const PROSE_MODIFIERS: &[&str] = &[
    "option", "shift", "control", "command", "super", "win", "windows", "meta",
];

/// Words before a shortcut that show it really is one.
const SHORTCUT_CUES: &[&str] = &[
    "press", "pressing", "pressed", "hit", "hitting", "tap", "tapping", "hold", "holding",
    "shortcut", "hotkey", "key", "keys",
];

/// Whether a single everyday-word modifier plus `key` reads as prose rather than a shortcut.
fn is_prose_shortcut(modifier: &str, key: &str, spoken: &str, prev: &str) -> bool {
    let modifier = modifier.to_ascii_lowercase();
    let spoken = spoken.to_ascii_lowercase();
    if !PROSE_MODIFIERS.contains(&modifier.as_str())
        || SHORTCUT_CUES.contains(&prev)
        || spoken.contains('+')
        || spoken.contains("plus")
    {
        return false;
    }
    let key = key.to_ascii_lowercase();
    if key.len() == 1 {
        return modifier == "option"
            || key == "a"
            || key == "i"
            || key.bytes().all(|b| b.is_ascii_digit());
    }
    if matches!(
        key.as_str(),
        "home" | "end" | "insert" | "delete" | "return"
    ) {
        return true;
    }
    // "the meta tab", "Windows space": these four need a letter or function key to be a shortcut.
    let function_key = key.starts_with('f') && key[1..].trim().parse::<u8>().is_ok();
    matches!(modifier.as_str(), "option" | "windows" | "meta" | "super") && !function_key
}

fn canonical_mod(side: Option<&str>, mod_key: &str) -> String {
    let lower = mod_key.to_ascii_lowercase();
    let base = match lower.as_str() {
        "ctrl" | "control" => "Ctrl",
        "alt" => "Alt",
        "shift" => "Shift",
        "cmd" | "command" => "Cmd",
        "opt" | "option" => "Option",
        "win" | "windows" | "super" => "Win",
        "meta" => "Meta",
        _ => return mod_key.to_string(),
    };

    if let Some(s) = side {
        format!("{} {}", capitalize(s), base)
    } else {
        base.to_string()
    }
}

fn canonical_key(key: &str) -> String {
    let k = key
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(|c| c.to_lowercase())
        .collect::<String>();
    match k.as_str() {
        "space" => "Space".to_string(),
        "enter" | "return" => "Enter".to_string(),
        "tab" => "Tab".to_string(),
        "backspace" => "Backspace".to_string(),
        "delete" | "del" => "Delete".to_string(),
        "escape" | "esc" => "Esc".to_string(),
        "insert" => "Insert".to_string(),
        "home" => "Home".to_string(),
        "end" => "End".to_string(),
        "pageup" => "Page Up".to_string(),
        "pagedown" => "Page Down".to_string(),
        "uparrow" | "arrowup" => "Up Arrow".to_string(),
        "downarrow" | "arrowdown" => "Down Arrow".to_string(),
        "leftarrow" | "arrowleft" => "Left Arrow".to_string(),
        "rightarrow" | "arrowright" => "Right Arrow".to_string(),
        other
            if other.starts_with('f')
                && other.len() <= 3
                && other[1..].chars().all(|c| c.is_ascii_digit()) =>
        {
            format!("F{}", &other[1..])
        }
        other if other.len() == 1 && other.chars().all(|c| c.is_ascii_alphabetic()) => {
            other.to_ascii_uppercase()
        }
        _ => key.to_string(),
    }
}

/// Spaces out shortcuts written as one hyphenated word, so `format_shortcuts` sees them.
/// A single modifier counts only where the hyphenated form is not ordinary prose.
fn split_joined_shortcuts(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut last_end = 0;

    for caps in JOINED_SHORTCUT_REGEX.captures_iter(text) {
        let entire = caps.get(0).unwrap();
        let key = &caps[2];
        let modifiers: Vec<&str> = JOINED_MODIFIER_REGEX
            .find_iter(&caps[1])
            .map(|m| m.as_str())
            .collect();
        let before = text[..entire.start()].chars().next_back();
        let mut after = text[entire.end()..].chars();
        let inside_a_word = matches!(before, Some('-' | '_' | '.' | '/' | '\\'))
            || match after.next() {
                Some('-' | '_' | '/' | '\\' | '\'' | '’') => true,
                Some('.') => after.next().is_some_and(char::is_alphanumeric),
                _ => false,
            };
        let is_shortcut = match modifiers.as_slice() {
            [single] => match single.to_ascii_lowercase().as_str() {
                "ctrl" | "cmd" => true,
                "alt" => key.len() > 1,
                _ => false,
            },
            _ => true,
        };
        if inside_a_word || !is_shortcut {
            continue;
        }

        result.push_str(&text[last_end..entire.start()]);
        result.push_str(&modifiers.join(" + "));
        result.push_str(" + ");
        result.push_str(key);
        last_end = entire.end();
    }

    result.push_str(&text[last_end..]);
    result
}

pub fn format_shortcuts(text: &str) -> String {
    let text = &split_joined_shortcuts(text);
    let mut result = String::with_capacity(text.len());
    let mut last_end = 0;

    for caps in SHORTCUT_REGEX.captures_iter(text) {
        let entire = caps.get(0).unwrap();
        let start = entire.start();
        let end = entire.end();

        let side1 = caps.get(1).map(|m| m.as_str());
        let mod1 = caps.get(2).map(|m| m.as_str()).unwrap();
        let side2 = caps.get(3).map(|m| m.as_str());
        let mod2 = caps.get(4).map(|m| m.as_str());
        let side3 = caps.get(5).map(|m| m.as_str());
        let mod3 = caps.get(6).map(|m| m.as_str());
        let key = caps.get(7).map(|m| m.as_str()).unwrap();

        // "win U.S. support", "super p-branes": the letter opens a word.
        let mut after = text[end..].chars();
        if key.len() == 1
            && matches!(after.next(), Some('.' | '-' | '\'' | '\u{2019}'))
            && after.next().is_some_and(char::is_alphanumeric)
        {
            continue;
        }

        if mod2.is_none()
            && mod3.is_none()
            && is_prose_shortcut(mod1, key, entire.as_str(), &previous_word(text, start))
        {
            continue;
        }

        result.push_str(&text[last_end..start]);

        let mut parts = Vec::with_capacity(4);
        parts.push(canonical_mod(side1, mod1));
        if let Some(m2) = mod2 {
            parts.push(canonical_mod(side2, m2));
        }
        if let Some(m3) = mod3 {
            parts.push(canonical_mod(side3, m3));
        }
        parts.push(canonical_key(key));

        result.push_str(&parts.join(" + "));
        last_end = end;
    }

    result.push_str(&text[last_end..]);
    result
}

const CASING_STOP_WORDS: &[&str] = &[
    "equals", "equal", "===", "==", "=", "open", "close", "here", "there", "to", "with", "from",
    "for", "in", "on", "at", "by", "as", "is", "was", "are", "were", "null", "true", "false",
    "and", "or", "then",
];

/// A first word that shows the casing name is being talked about, not used as a command.
const CASING_PROSE_STARTS: &[&str] = &[
    "the",
    "a",
    "an",
    "this",
    "these",
    "that",
    "and",
    "or",
    "here",
    "there",
    "was",
    "are",
    "were",
    "instead",
    "because",
    "naming",
    "convention",
    "conventions",
    "variables",
    "identifiers",
];

/// The same for a preposition when one of these follows ("snake case for the column names"),
/// while "on click" and "for each" stay identifiers.
const CASING_PROSE_OBJECTS: &[&str] = &[
    "the", "a", "an", "this", "these", "that", "our", "my", "your", "all", "most",
];

fn is_casing_prose(text: &str, cmd_start: usize, tokens: &[&str]) -> bool {
    let word = |i: usize| {
        tokens
            .get(i)
            .map(|t| t.trim_end_matches(|c: char| c.is_ascii_punctuation()))
            .unwrap_or_default()
            .to_ascii_lowercase()
    };
    let first = word(0);
    CASING_PROSE_STARTS.contains(&first.as_str())
        || (first == "is" && previous_word(text, cmd_start).is_empty())
        || (matches!(
            first.as_str(),
            "for" | "in" | "on" | "at" | "by" | "as" | "with" | "from" | "to"
        ) && CASING_PROSE_OBJECTS.contains(&word(1).as_str()))
}

const PREPOSITION_ID_PARTS: &[&str] = &[
    "id", "string", "file", "json", "user", "client", "event", "data", "token", "name",
];

pub fn format_casing_commands(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut last_end = 0;

    for caps in CASING_CMD_REGEX.captures_iter(text) {
        let entire = caps.get(0).unwrap();
        let cmd_start = entire.start();
        let cmd_end = entire.end();
        if cmd_start < last_end {
            continue;
        }

        let cmd_raw = caps.get(1).unwrap().as_str();
        let cmd = cmd_raw
            .chars()
            .filter(|c| !c.is_whitespace())
            .flat_map(|c| c.to_lowercase())
            .collect::<String>();

        result.push_str(&text[last_end..cmd_start]);

        let rem = &text[cmd_end..];
        let tokens: Vec<&str> = rem.split_whitespace().collect();
        let mut words: Vec<&str> = Vec::new();

        if is_casing_prose(text, cmd_start, &tokens) {
            result.push_str(entire.as_str());
            last_end = cmd_end;
            continue;
        }

        for (i, &t) in tokens.iter().enumerate() {
            let clean_t = t.trim_end_matches(|c: char| c.is_ascii_punctuation());
            let lower_clean = clean_t.to_ascii_lowercase();

            if i > 0 && CASING_STOP_WORDS.contains(&lower_clean.as_str()) {
                let is_preposition = matches!(
                    lower_clean.as_str(),
                    "by" | "to" | "for" | "with" | "from" | "in"
                );
                if is_preposition && i + 1 < tokens.len() {
                    let next_clean = tokens[i + 1]
                        .trim_end_matches(|c: char| c.is_ascii_punctuation())
                        .to_ascii_lowercase();
                    if PREPOSITION_ID_PARTS.contains(&next_clean.as_str()) {
                        words.push(clean_t);
                        continue;
                    }
                }
                break;
            }

            if clean_t.is_empty() || words.len() >= 6 {
                break;
            }
            words.push(clean_t);
            if clean_t.len() < t.len() {
                break;
            }
        }

        if words.is_empty() {
            result.push_str(&text[cmd_start..cmd_end]);
            last_end = cmd_end;
            continue;
        }

        let transformed = match cmd.as_str() {
            "camelcase" => {
                let first = words[0].to_ascii_lowercase();
                let rest: String = words[1..].iter().map(|w| capitalize(w)).collect();
                format!("{}{}", first, rest)
            }
            "snakecase" => words
                .iter()
                .map(|w| w.to_ascii_lowercase())
                .collect::<Vec<_>>()
                .join("_"),
            "kebabcase" | "dashcase" => words
                .iter()
                .map(|w| w.to_ascii_lowercase())
                .collect::<Vec<_>>()
                .join("-"),
            "constantcase" | "uppersnakecase" | "screamingsnakecase" => words
                .iter()
                .map(|w| w.to_ascii_uppercase())
                .collect::<Vec<_>>()
                .join("_"),
            "pascalcase" => words.iter().map(|w| capitalize(w)).collect::<String>(),
            "dotcase" => words
                .iter()
                .map(|w| w.to_ascii_lowercase())
                .collect::<Vec<_>>()
                .join("."),
            _ => {
                result.push_str(&text[cmd_start..cmd_end]);
                last_end = cmd_end;
                continue;
            }
        };

        result.push_str(&transformed);
        // The words are slices of `rem`, so this end is exact even when a word repeats.
        let last_word = words.last().unwrap();
        last_end =
            cmd_end + (last_word.as_ptr() as usize - rem.as_ptr() as usize) + last_word.len();
    }

    result.push_str(&text[last_end..]);
    result
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => {
            first.to_uppercase().collect::<String>() + &chars.as_str().to_ascii_lowercase()
        }
    }
}

const ENGLISH_STOP_WORDS: &[&str] = &[
    "a", "i", "am", "an", "as", "at", "be", "by", "do", "go", "he", "hi", "if", "in", "is", "it",
    "me", "my", "no", "of", "oh", "ok", "on", "or", "so", "to", "up", "us", "we",
];

/// "ten minus x" is arithmetic, not a flag.
const NUMBER_WORDS: &[&str] = &[
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
    "twenty",
    "thirty",
    "forty",
    "fifty",
    "sixty",
    "seventy",
    "eighty",
    "ninety",
    "hundred",
    "thousand",
    "million",
    "billion",
    "equals",
    "equal",
];

/// Whether `flag` can be a short option: one or two letters that are not a word, or a longer
/// cluster no English word could be ("xvf").
pub(crate) fn is_short_flag(flag: &str) -> bool {
    let lower = flag.to_ascii_lowercase();
    if lower.len() <= 2 {
        return !ENGLISH_STOP_WORDS.contains(&lower.as_str());
    }
    !lower.contains(['a', 'e', 'i', 'o', 'u', 'y'])
}

/// Splits a flag the recognizer glued to its command ("git commit-m" ->
/// "git commit -m") when a command-line program is named earlier in the
/// sentence; "a check-in" and "plan-b" stay.
fn split_glued_flags(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last_end = 0;
    for caps in GLUED_FLAG_REGEX.captures_iter(text) {
        let whole = caps.get(0).unwrap();
        let command = caps[1].to_ascii_lowercase();
        let flag = &caps[2];
        let joined = |at: Option<char>| at == Some('-');
        if joined(text[..whole.start()].chars().last())
            || joined(text[whole.end()..].chars().next())
            || !is_short_flag(flag)
        {
            continue;
        }
        let tool_named = tool_named_before(text, whole.start());
        let is_command = CLI_TOOLS.contains(&command.as_str())
            || (CLI_SUBCOMMANDS.contains(&command.as_str()) && tool_named);
        if !is_command {
            continue;
        }
        out.push_str(&text[last_end..caps.get(1).unwrap().end()]);
        out.push_str(" -");
        out.push_str(flag);
        last_end = whole.end();
    }
    out.push_str(&text[last_end..]);
    out
}

/// Whether a command-line program ("git", "npm") is named earlier in the
/// sentence that `at` is in.
fn tool_named_before(text: &str, at: usize) -> bool {
    let sentence_start = text[..at].rfind(['.', '?', '!', '\n']).map_or(0, |i| i + 1);
    text[sentence_start..at]
        .split_whitespace()
        .map(|w| {
            w.trim_matches(|c: char| !c.is_alphanumeric())
                .to_ascii_lowercase()
        })
        .any(|w| CLI_TOOLS.contains(&w.as_str()))
}

pub fn format_cli_flags(text: &str) -> String {
    let text = LS_LAW_REGEX.replace_all(text, "$ls -la");
    let text = split_glued_flags(&text);
    let text = CLI_DOUBLE_DASH_REGEX.replace_all(&text, "--$1");

    let mut result = String::with_capacity(text.len());
    let mut last_end = 0;

    for caps in CLI_SINGLE_DASH_REGEX.captures_iter(&text) {
        let entire = caps.get(0).unwrap();
        let start = entire.start();
        let end = entire.end();
        let flag = caps.get(1).unwrap().as_str();

        if !is_short_flag(flag) {
            continue;
        }

        let prev = previous_word(&text, start);
        if prev.len() == 1
            || NUMBER_WORDS.contains(&prev.as_str())
            || DETERMINERS.contains(&prev.as_str())
        {
            continue;
        }

        let pre = text[..start].trim_end();
        if let Some(last_ch) = pre.chars().last() {
            if last_ch.is_ascii_digit() {
                continue;
            }
        }

        // "minus x and y" is arithmetic, but after a named program ("git
        // commit dash m and push") the flag stands.
        let post = text[end..].trim_start();
        if let Some(next_word) = post.split_whitespace().next() {
            let nw = next_word.to_ascii_lowercase();
            if matches!(nw.as_str(), "of" | "and" | "or") && !tool_named_before(&text, start) {
                continue;
            }
        }

        result.push_str(&text[last_end..start]);
        result.push('-');
        result.push_str(flag);
        last_end = end;
    }

    result.push_str(&text[last_end..]);
    result
}

pub fn format_symbols(text: &str) -> String {
    let mut formatted = text.to_string();
    for (pattern, replacement) in CODE_SYMBOLS.iter() {
        formatted = replace_unless(&formatted, pattern, replacement, |text, m| {
            let prev = previous_word(text, m.start());
            m.as_str().to_ascii_lowercase().starts_with("logical")
                && (text[..m.start()].trim_end().ends_with(',')
                    || DETERMINERS.contains(&prev.as_str())
                    || DESCRIPTIVE_CUES.contains(&prev.as_str()))
        });
    }
    formatted
}

pub fn format_web_and_ext(text: &str) -> String {
    WEB_AND_EXT_REGEX
        .replace_all(text, |caps: &Captures| {
            let host = caps[1].to_ascii_lowercase();
            if DETERMINERS.contains(&host.as_str()) || NOT_A_HOST.contains(&host.as_str()) {
                caps[0].to_string()
            } else {
                format!("{}.{}", &caps[1], &caps[2])
            }
        })
        .to_string()
}

/// Joins spoken address parts: "priya dot sharma" -> "priya.sharma",
/// "ananya underscore k" -> "ananya_k", lowercased.
fn join_address(spoken: &str) -> String {
    spoken
        .split_whitespace()
        .map(|word| match word.to_ascii_lowercase().as_str() {
            "dot" => ".".to_string(),
            "underscore" => "_".to_string(),
            "dash" | "hyphen" => "-".to_string(),
            other => other.to_string(),
        })
        .collect()
}

fn has_email_cue(before: &str) -> bool {
    let words: Vec<String> = before
        .split_whitespace()
        .map(str::to_ascii_lowercase)
        .collect();
    // "Send it to sales at …", "reach us at info at …".
    let sent = words.last().is_some_and(|last| last == "to")
        && words.iter().rev().take(6).any(|word| {
            matches!(
                word.as_str(),
                "send" | "sent" | "sending" | "forward" | "reply" | "goes"
            )
        });
    if sent || words.last().is_some_and(|last| last == "at") {
        return true;
    }
    before.split_whitespace().rev().take(3).any(|word| {
        let word = word
            .trim_matches(|c: char| !c.is_alphanumeric())
            .to_ascii_lowercase();
        EMAIL_CUES.contains(&word.as_str())
    })
}

/// Writes spoken email addresses. "at the rate" and "at sign" always mean @;
/// a plain "at" does when the name part is joined ("priya dot sharma"), is not
/// a common English word ("priya"), or follows an email cue ("contact sales").
/// So "look at google dot com" and "meet the team at acme dot com" stay prose,
/// and an address followed by a path ("docs at example.com/setup") is a web
/// address, not an email.
pub fn format_spoken_emails(text: &str) -> String {
    SPOKEN_EMAIL
        .replace_all(text, |caps: &Captures| {
            let name = &caps[1];
            let lower = name.to_ascii_lowercase();
            let explicit = !caps[2].trim().eq_ignore_ascii_case("at");
            let joined = name.contains(['.', '_', '-']) || name.split_whitespace().count() > 1;
            let whole = caps.get(0).unwrap();
            let start = whole.start();
            let rest = text[whole.end()..].trim_start();
            let is_web_path =
                rest.starts_with('/') || rest.to_ascii_lowercase().starts_with("slash ");
            // "Tatoeba at tatoeba.org" names a site, and "I'm at home" no one.
            let own_site = !explicit
                && caps[3]
                    .to_ascii_lowercase()
                    .starts_with(&format!("{lower}."));
            let is_email = !is_web_path
                && !own_site
                && !text[..start].ends_with(['\'', '\u{2019}'])
                && (explicit
                    || joined
                    || (!NOT_EMAIL_NAMES.contains(&lower.as_str())
                        && (!super::text::is_common_word(&lower)
                            || has_email_cue(&text[..start]))));
            if is_email {
                format!("{}@{}", join_address(name), join_address(&caps[3]))
            } else {
                caps[0].to_string()
            }
        })
        .into_owned()
}

/// Joins spoken path parts onto a web address: "example.com slash docs slash
/// setup" -> "example.com/docs/setup".
pub fn format_spoken_paths(text: &str) -> String {
    let mut current = text.to_string();
    loop {
        let next = SPOKEN_PATH.replace_all(&current, "${1}/${2}").into_owned();
        if next == current {
            return current;
        }
        current = next;
    }
}

pub fn format_spoken_parens(text: &str) -> String {
    let mut formatted = text.to_string();
    for (pattern, replacement) in SPOKEN_PARENS.iter() {
        formatted = pattern.replace_all(&formatted, *replacement).to_string();
    }
    let spoken = formatted != text;
    for (pattern, replacement) in CLEAN_PAREN_SPACES.iter() {
        formatted = pattern.replace_all(&formatted, *replacement).to_string();
    }
    PAREN_ATTACH
        .replace_all(&formatted, |caps: &Captures| {
            let start = caps.get(0).unwrap().start();
            let inside = caps[2].trim_end_matches(')');
            let year = inside.len() == 4 && inside.bytes().all(|b| b.is_ascii_digit());
            let called = matches!(
                previous_word(&formatted, start).as_str(),
                "call" | "calls" | "calling" | "function" | "method" | "run" | "invoke"
            );
            let is_call = inside.is_empty()
                || (spoken
                    && !year
                    && !inside.starts_with(char::is_uppercase)
                    && (called || !super::text::is_common_word(&caps[1].to_ascii_lowercase())));
            if is_call {
                format!("{}({}", &caps[1], &caps[2])
            } else {
                caps[0].to_string()
            }
        })
        .into_owned()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Layout {
    Line,
    Paragraph,
    Bullet,
}

impl Layout {
    fn from_spoken(command: &str) -> Self {
        let command = command.to_ascii_lowercase();
        if command.contains("paragraph") {
            Self::Paragraph
        } else if command.contains("bullet") {
            Self::Bullet
        } else {
            Self::Line
        }
    }

    /// Whether the words are ordinary prose ("a new line of products", "the
    /// second bullet point says") rather than a command.
    fn is_prose(self, previous: &str, next: &str) -> bool {
        if DETERMINERS.contains(&previous) || LAYOUT_NOUN_CUES.contains(&previous) {
            return true;
        }
        match self {
            Self::Line => matches!(next, "of" | "item" | "items" | "character" | "characters"),
            Self::Paragraph => next == "of",
            Self::Bullet => matches!(
                next,
                "of" | "is" | "was" | "says" | "said" | "list" | "lists"
            ),
        }
    }

    fn push_to(self, out: &mut String) {
        out.truncate(out.trim_end_matches([' ', '\t']).len());
        let breaks = out.len() - out.trim_end_matches('\n').len();
        match self {
            Self::Line if !out.is_empty() && breaks < 2 => out.push('\n'),
            Self::Paragraph if !out.is_empty() => {
                for _ in breaks..2 {
                    out.push('\n');
                }
            }
            Self::Bullet => {
                // Two bullets with nothing between them make one.
                if out == "-" || out.ends_with("\n-") {
                    out.push(' ');
                    return;
                }
                drop_list_item_period(out);
                if !out.is_empty() && breaks == 0 {
                    out.push('\n');
                }
                out.push_str("- ");
            }
            _ => {}
        }
    }
}

/// Removes the period the recognizer ends a list item with ("- Milk." → "- Milk").
fn drop_list_item_period(out: &mut String) {
    let last_line = out.rsplit('\n').next().unwrap_or_default();
    if last_line.starts_with("- ") && out.ends_with('.') && !out.ends_with("..") {
        out.pop();
    }
}

/// Adds text that follows the command; the first word after a line break gets
/// a capital unless it already has one somewhere ("iPhone" stays).
fn push_after_layout(out: &mut String, segment: &str, capital_owed: &mut bool) {
    if !*capital_owed {
        out.push_str(segment);
        return;
    }
    let segment = segment.trim_start();
    if segment.is_empty() {
        return;
    }
    *capital_owed = false;
    let word_end = segment
        .find(|c: char| c.is_whitespace())
        .unwrap_or(segment.len());
    let word = &segment[..word_end];
    let mut chars = word.chars();
    match chars.next() {
        Some(first) if first.is_lowercase() && !word.chars().any(char::is_uppercase) => {
            out.extend(first.to_uppercase());
            out.push_str(chars.as_str());
            out.push_str(&segment[word_end..]);
        }
        _ => out.push_str(segment),
    }
}

/// Where the spoken layout commands start, leaving out prose such as "a new
/// line of products".
pub(crate) fn layout_command_starts(text: &str) -> Vec<usize> {
    SPOKEN_LAYOUT
        .captures_iter(text)
        .filter_map(|caps| {
            let (whole, command) = (caps.get(0).unwrap(), caps.get(1).unwrap());
            let layout = Layout::from_spoken(command.as_str());
            let previous = previous_word(text, command.start());
            (!layout.is_prose(&previous, &next_word(text, whole.end()))).then_some(command.start())
        })
        .collect()
}

/// Turns the spoken commands "new line", "new paragraph" and "bullet point" (or
/// "new bullet") into a line break, a blank line and a "- " list item. Never
/// leaves a break or an empty item at the start or end.
pub fn format_layout(text: &str) -> String {
    format_layout_with(text, false)
}

/// As [`format_layout`]; `keep_commas` keeps a comma or semicolon before a
/// command, as when it was spoken ("Hi Sam comma new line" → "Hi Sam,").
fn format_layout_with(text: &str, keep_commas: bool) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last_end = 0;
    let mut capital_owed = false;
    for caps in SPOKEN_LAYOUT.captures_iter(text) {
        let (whole, command) = (caps.get(0).unwrap(), caps.get(1).unwrap());
        let layout = Layout::from_spoken(command.as_str());
        let previous = previous_word(text, command.start());
        if layout.is_prose(&previous, &next_word(text, whole.end())) {
            continue;
        }
        let greeting_comma = out.is_empty()
            && whole.as_str().trim_start().starts_with(',')
            && GREETING_LINE.is_match(text[last_end..whole.start()].trim());
        let before = if keep_commas || greeting_comma {
            command.start()
        } else {
            whole.start()
        };
        push_after_layout(&mut out, &text[last_end..before], &mut capital_owed);
        layout.push_to(&mut out);
        capital_owed = true;
        last_end = whole.end();
    }
    push_after_layout(&mut out, &text[last_end..], &mut capital_owed);

    out.truncate(out.trim_end().len());
    if out == "-" || out.ends_with("\n-") {
        out.pop();
        out.truncate(out.trim_end().len());
    }
    drop_list_item_period(&mut out);
    out
}

pub fn format_technical_terms(text: &str) -> String {
    let mut current = join_split_names(text);

    for (pattern, replacement) in TECHNICAL_TERMS.iter() {
        let mut result = String::with_capacity(current.len());
        let mut last_end = 0;

        for caps in pattern.captures_iter(&current) {
            let entire = caps.get(0).unwrap();
            let start = entire.start();
            let end = entire.end();

            if start > 0 && current[..start].ends_with('.') {
                continue;
            }
            // "http://…" and "github.com" are addresses, written small.
            let rest = &current[end..];
            if rest.starts_with("://")
                || [".com", ".org", ".net", ".io", ".dev"]
                    .iter()
                    .any(|tld| rest.starts_with(tld))
            {
                continue;
            }

            result.push_str(&current[last_end..start]);
            result.push_str(replacement);
            last_end = end;
        }

        result.push_str(&current[last_end..]);
        current = result;
    }
    if RAM.is_match(&current) && MEMORY_TALK.is_match(&current) {
        current = RAM.replace_all(&current, "RAM").into_owned();
    }

    current
}

/// "Fast API" with a capital F after a lowercase word is the framework's name
/// ("run the Fast API service"); "a fast API" and a sentence-opening "Fast"
/// stay as written.
static FAST_API: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"\b([a-z][a-z']*,?\s+)Fast API\b").unwrap());

/// "the fast API service", all lowercase, is the framework only in a sentence
/// that also names a Python tool; "a fast API service" always stays.
static FAST_API_SERVICE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"\b((?:the|this|that|our|your|my|their|run|start|restart|deploy)\s+)fast API(\s+(?:service|app|server|backend|project|container|application|endpoints?)\b)",
    )
    .unwrap()
});
/// "1 half cup" and "2 thirds": half digits, half words. Words read better.
/// The word before is read too, so a date or a label keeps its number.
static MIXED_FRACTION: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(^|\S+\s|\s)([1-3])\s(half|thirds?|quarters?|fourths?|fifths?)\b").unwrap()
});
/// Words whose number is a date or a label: "On July 1 half of us left."
const NUMBERED: &[&str] = &[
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
    "step",
    "part",
    "phase",
    "chapter",
    "page",
    "version",
    "option",
    "number",
    "at",
    "by",
    "before",
    "after",
    "until",
];
static PYTHON_TOOL: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"\b(?:Python|PyTorch|NumPy|Docker|Pydantic|Uvicorn|Flask|Django)\b").unwrap()
});

/// Applies all technical and shortcut normalizations to transcription text.
pub fn apply_technical_formatting(text: &str) -> String {
    apply_technical_formatting_with(text, false)
}

/// As [`apply_technical_formatting`]; `keep_layout_commas` keeps a spoken
/// comma before "new line" and the other layout commands.
pub fn apply_technical_formatting_with(text: &str, keep_layout_commas: bool) -> String {
    let text = super::numbered_list::format_numbered_list(text);
    let text = format_layout_with(&text, keep_layout_commas);
    let text = format_casing_commands(&text);
    let text = format_spoken_parens(&text);
    let text = format_shortcuts(&text);
    let text = format_cli_flags(&text);
    let text = format_symbols(&text);
    let text = format_web_and_ext(&text);
    let text = format_technical_terms(&text);
    let text = format_spoken_emails(&text);
    let text = format_spoken_paths(&text);
    let text = MIXED_FRACTION.replace_all(&text, |found: &regex::Captures| {
        let number = match &found[2] {
            "1" => "one",
            "2" => "two",
            _ => "three",
        };
        let word_before = found[1].trim_end().to_lowercase();
        if NUMBERED.contains(&word_before.as_str()) {
            return found[0].to_string();
        }
        // One takes the singular; "1 thirds" is something else.
        if (number == "one") == found[3].ends_with('s') {
            return found[0].to_string();
        }
        format!("{}{number} {}", &found[1], &found[3])
    });
    let text = FAST_API.replace_all(&text, "${1}FastAPI");
    if PYTHON_TOOL.is_match(&text) {
        FAST_API_SERVICE
            .replace_all(&text, "${1}FastAPI${2}")
            .into_owned()
    } else {
        text.into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_user_exact_prompt() {
        let input = "Yes I guess, continue with left alt space using this voice workspace only.";
        let expected =
            "Yes I guess, continue with Left Alt + Space using this voice workspace only.";
        assert_eq!(apply_technical_formatting(input), expected);
    }

    #[test]
    fn fractions_are_written_in_words() {
        for (input, expected) in [
            ("Add 1 half cup of sugar.", "Add one half cup of sugar."),
            (
                "2 thirds of the team agreed",
                "two thirds of the team agreed",
            ),
            (
                "It took 3 quarters of an hour",
                "It took three quarters of an hour",
            ),
            ("The ratio is 2.1 half full", "The ratio is 2.1 half full"),
            ("He finished 2 third laps", "He finished 2 third laps"),
            ("On July 1 half of us left", "On July 1 half of us left"),
            ("Step 1 half works", "Step 1 half works"),
        ] {
            assert_eq!(apply_technical_formatting(input), expected);
        }
    }

    #[test]
    fn joined_shortcuts_are_spaced_out() {
        for (input, expected) in [
            ("Press Ctrl-Shift-P.", "Press Ctrl + Shift + P."),
            ("Press CtrlShift-P.", "Press Ctrl + Shift + P."),
            ("use ctrl-c, then ctrl-v", "use Ctrl + C, then Ctrl + V"),
            (
                "Alt-Tab and left alt-space",
                "Alt + Tab and Left Alt + Space",
            ),
            ("Alt-F4 closes it", "Alt + F4 closes it"),
            ("Control-Alt-Delete", "Ctrl + Alt + Delete"),
        ] {
            assert_eq!(apply_technical_formatting(input), expected);
        }
    }

    #[test]
    fn joined_prose_is_left_alone() {
        for prose in [
            "an alt-right group and a win-win deal",
            "pick option-2 over option-b",
            "a shift-1 schedule and control-f plan",
            "the command-line tool and a windows-8 laptop",
            "the ctrl-c-handler module",
            "a non-alt-tab design",
            "an alt-a entry",
        ] {
            assert_eq!(apply_technical_formatting(prose), prose);
        }
    }

    #[test]
    fn test_shortcuts_variations() {
        assert_eq!(
            apply_technical_formatting("continue with left alt + space"),
            "continue with Left Alt + Space"
        );
        assert_eq!(
            apply_technical_formatting("continue with left alt plus space"),
            "continue with Left Alt + Space"
        );
        assert_eq!(
            apply_technical_formatting("press right alt space"),
            "press Right Alt + Space"
        );
        assert_eq!(
            apply_technical_formatting("hit alt tab to switch windows"),
            "hit Alt + Tab to switch windows"
        );
        assert_eq!(
            apply_technical_formatting("Press ctrl c then ctrl v."),
            "Press Ctrl + C then Ctrl + V."
        );
        assert_eq!(
            apply_technical_formatting("Use control shift p to open command palette."),
            "Use Ctrl + Shift + P to open command palette."
        );
        assert_eq!(
            apply_technical_formatting("Hit alt f4 to exit."),
            "Hit Alt + F4 to exit."
        );
        assert_eq!(
            apply_technical_formatting("Win r opens the run prompt."),
            "Win + R opens the run prompt."
        );
        assert_eq!(
            apply_technical_formatting("Command option esc opens task manager."),
            "Cmd + Option + Esc opens task manager."
        );
        assert_eq!(
            apply_technical_formatting("Shift tab moves backward."),
            "Shift + Tab moves backward."
        );
    }

    #[test]
    fn test_casing_commands() {
        assert_eq!(
            apply_technical_formatting("Let us use camel case user id here."),
            "Let us use userId here."
        );
        assert_eq!(
            apply_technical_formatting(
                "Function camel case get user details open paren close paren"
            ),
            "Function getUserDetails()"
        );
        assert_eq!(
            apply_technical_formatting("Call foo open paren x close paren now."),
            "Call foo(x) now."
        );
        // Lab F75: a remark in parentheses keeps its space.
        assert_eq!(
            apply_technical_formatting(
                "The fix open parenthesis see the log close parenthesis is ready."
            ),
            "The fix (see the log) is ready."
        );
        assert_eq!(
            apply_technical_formatting("Set snake case auth token to null."),
            "Set auth_token to null."
        );
        assert_eq!(
            apply_technical_formatting("Use kebab case primary button style."),
            "Use primary-button-style."
        );
        assert_eq!(
            apply_technical_formatting("Define constant case max retry count equals five."),
            "Define MAX_RETRY_COUNT equals five."
        );
        assert_eq!(
            apply_technical_formatting("Class pascal case app notification manager."),
            "Class AppNotificationManager."
        );
        assert_eq!(
            apply_technical_formatting("Package dot case com example test."),
            "Package com.example.test."
        );
    }

    #[test]
    fn test_cli_flags() {
        assert_eq!(
            apply_technical_formatting("Run cargo test double dash nocapture."),
            "Run cargo test --nocapture."
        );
        assert_eq!(
            apply_technical_formatting("Git commit minus m in backticks initial commit."),
            "Git commit -m in backticks initial commit."
        );
        assert_eq!(
            apply_technical_formatting("Execute ls minus la in the terminal."),
            "Execute ls -la in the terminal."
        );
        assert_eq!(
            apply_technical_formatting("Git pull double dash rebase."),
            "Git pull --rebase."
        );
    }

    #[test]
    fn glued_flags_are_split_off() {
        // Lab F109, F121, F123: the recognizer glues a spoken flag to its command.
        for (heard, written) in [
            ("Run git commit-m and push.", "Run git commit -m and push."),
            (
                "Run npm install-g TypeScript.",
                "Run npm install -g TypeScript.",
            ),
            (
                "Use git push-f only on your own branch.",
                "Use git push -f only on your own branch.",
            ),
            (
                "Type ls-la to list the files.",
                "Type ls -la to list the files.",
            ),
            // Lab F122: "la" heard as "law".
            (
                "Type ls-law to list the files.",
                "Type ls -la to list the files.",
            ),
            ("Run ls dash law in the repo.", "Run ls -la in the repo."),
            ("The court else-law stays.", "The court else-law stays."),
            ("Talks on law and order.", "Talks on law and order."),
            ("Git add-p, then commit.", "Git add -p, then commit."),
        ] {
            assert_eq!(apply_technical_formatting(heard), written, "{heard}");
        }
        for text in [
            // Lab F124, and glued words with no program named.
            "We set up a check-in with the team.",
            "Always commit-m messages in English.",
            "We need a plan-b. Git is fine.",
            "Run the T-shirt build-x test.",
            "Use git, then push-on.",
        ] {
            assert_eq!(apply_technical_formatting(text), text, "{text}");
        }
    }

    /// Lab F109 with Cohere Transcribe 2 Nano, which keeps "dash m" as words:
    /// after a named program a flag stands before "and", "or" or "of".
    #[test]
    fn spoken_flag_before_and_after_a_program() {
        assert_eq!(
            apply_technical_formatting("Run git commit dash m and push."),
            "Run git commit -m and push."
        );
        assert_eq!(
            apply_technical_formatting("Run npm install minus g or use yarn."),
            "Run npm install -g or use yarn."
        );
        for text in [
            // No program named: arithmetic or ordinary words stay.
            "Take ten minus x and y.",
            "Add a dash of salt.",
            "We made a dash m and left.",
        ] {
            assert_eq!(apply_technical_formatting(text), text, "{text}");
        }
    }

    #[test]
    fn test_code_symbols() {
        assert_eq!(
            apply_technical_formatting("Const add equals x fat arrow x plus 1."),
            "Const add equals x => x plus 1."
        );
        assert_eq!(
            apply_technical_formatting("If x double equals y double ampersand is valid"),
            "If x == y && is valid"
        );
        assert_eq!(
            apply_technical_formatting("If token not equals null"),
            "If token != null"
        );
        assert_eq!(
            apply_technical_formatting("Value double question mark default value"),
            "Value ?? default value"
        );
        assert_eq!(
            apply_technical_formatting("Count plus equals 1"),
            "Count += 1"
        );
        assert_eq!(
            apply_technical_formatting("Use std double colon fs"),
            "Use std::fs"
        );
    }

    #[test]
    fn test_web_and_extensions() {
        assert_eq!(
            apply_technical_formatting("Go to google dot com."),
            "Go to google.com."
        );
        assert_eq!(
            apply_technical_formatting("Open schema dot json and config dot toml."),
            "Open schema.json and config.toml."
        );
        assert_eq!(
            apply_technical_formatting("Edit index dot ts or app dot py."),
            "Edit index.ts or app.py."
        );
    }

    #[test]
    fn spoken_emails_and_paths() {
        for (input, expected) in [
            (
                "My email is priya dot sharma at gmail dot com.",
                "My email is priya.sharma@gmail.com.",
            ),
            (
                "My email is priya.sharma at gmail.com",
                "My email is priya.sharma@gmail.com",
            ),
            (
                "Send it to Priya at gmail dot com.",
                "Send it to priya@gmail.com.",
            ),
            (
                "Send it to nickel at the rate gmail dot com",
                "Send it to nickel@gmail.com",
            ),
            ("Ping sam at sign acme dot io.", "Ping sam@acme.io."),
            (
                "Send it to Nickel at the rategmail.com",
                "Send it to nickel@gmail.com",
            ),
            (
                "Docs at example.com/slash doc slash setup.",
                "Docs at example.com/doc/setup.",
            ),
            (
                "Contact sales at acme dot io for a quote.",
                "Contact sales@acme.io for a quote.",
            ),
            (
                "Write to ananya underscore k at outlook dot com",
                "Write to ananya_k@outlook.com",
            ),
            ("Email me at work dot com", "Email me at work.com"),
            (
                "Mail ops at mail dot acme dot co dot uk",
                "Mail ops@mail.acme.co.uk",
            ),
            (
                "The docs are at example dot com slash docs slash setup.",
                "The docs are at example.com/docs/setup.",
            ),
            ("Open github dot com slash vercel", "Open github.com/vercel"),
        ] {
            assert_eq!(apply_technical_formatting(input), expected, "{input}");
        }
    }

    #[test]
    fn at_and_slash_stay_in_prose() {
        for prose in [
            "Look at google.com for the answer.",
            "Meet the team at acme.com today.",
            "Contact us at acme.com today.",
            "Docs at example.com/setup.",
            "The demo at acme.io is live.",
            "We met at the office at noon.",
            "Charge it at the rate of five percent.",
            "Use and slash or sparingly.",
            "I looked at it yesterday.",
        ] {
            assert_eq!(apply_technical_formatting(prose), prose);
        }
    }

    #[test]
    fn test_technical_terms() {
        assert_eq!(
            apply_technical_formatting(
                "We should review postgresql, kubernetes and the rest api before release."
            ),
            "We should review PostgreSQL, kubernetes and the REST API before release."
        );
        assert_eq!(
            apply_technical_formatting("Akshat pushed the code to github for review."),
            "Akshat pushed the code to GitHub for review."
        );
        assert_eq!(
            apply_technical_formatting("Use oauth with a jwt on node js and redis."),
            "Use OAuth with a JWT on Node.js and redis."
        );
        assert_eq!(
            apply_technical_formatting("Running on arm64 cpu and checking cicd."),
            "Running on ARM64 CPU and checking CI/CD."
        );
    }

    #[test]
    fn names_split_in_two_are_joined() {
        // Lab F121 (both recognizers wrote "type script").
        for (heard, written) in [
            (
                "Run npm install -g type script.",
                "Run npm install -g TypeScript.",
            ),
            (
                "The app is written in Type Script and java script.",
                "The app is written in TypeScript and JavaScript.",
            ),
            (
                "Push it to git hub and then git lab.",
                "Push it to GitHub and then GitLab.",
            ),
            (
                "Which type script should the actor read?",
                "Which type script should the actor read?",
            ),
            ("Any java script will do.", "Any java script will do."),
        ] {
            assert_eq!(format_technical_terms(heard), written, "{heard}");
        }
    }

    /// The recognizers' actual output for the lab's E10 and E11 clips, and
    /// prose that must stay.
    #[test]
    fn spoken_library_names_are_written_as_names() {
        for (heard, written) in [
            (
                "Use Python, PyTorch, and NumberPy, and run the Fast API service in Docker.",
                "Use Python, PyTorch, and NumPy, and run the FastAPI service in Docker.",
            ),
            (
                "Use Python, pytorch, and Number Py, and run the fast api service.",
                "Use Python, PyTorch, and NumPy, and run the FastAPI service.",
            ),
            (
                "Put the fast API service behind the load balancer.",
                "Put the fast API service behind the load balancer.",
            ),
            (
                "We want a fast API service in Python.",
                "We want a fast API service in Python.",
            ),
            (
                "Open a pull request on GitHub and check the CI slash CD pipeline.",
                "Open a pull request on GitHub and check the CI/CD pipeline.",
            ),
            (
                "We need a fast API for search.",
                "We need a fast API for search.",
            ),
            (
                "Fast API calls keep it snappy.",
                "Fast API calls keep it snappy.",
            ),
            ("Pick a number, Py.", "Pick a number, Py."),
        ] {
            assert_eq!(apply_technical_formatting(heard), written, "{heard}");
        }
    }

    #[test]
    fn test_layout() {
        assert_eq!(
            apply_technical_formatting("First line period new line second line"),
            "First line period\nSecond line"
        );
    }

    #[test]
    fn layout_commands_lose_the_recognizers_punctuation() {
        for (spoken, written) in [
            ("Buy milk. New line. Call mom.", "Buy milk.\nCall mom."),
            ("Buy milk, new line, call mom.", "Buy milk\nCall mom."),
            (
                "Dear Sam, new paragraph. Thanks for the notes.",
                "Dear Sam,\n\nThanks for the notes.",
            ),
            (
                "Done. New line, new line. Next part.",
                "Done.\n\nNext part.",
            ),
            ("Hello new line iPhone works.", "Hello\niPhone works."),
            ("New line. Hello there.", "Hello there."),
            ("Hello there. New paragraph.", "Hello there."),
        ] {
            assert_eq!(format_layout(spoken), written, "{spoken}");
        }
    }

    #[test]
    fn a_greeting_line_keeps_its_comma() {
        // Lab F88 (the recognizer wrote the spoken "comma" itself).
        for (spoken, written) in [
            (
                "Hi Sam, new line thanks for the update.",
                "Hi Sam,\nThanks for the update.",
            ),
            (
                "Dear Priya and Sam, new paragraph the draft is attached.",
                "Dear Priya and Sam,\n\nThe draft is attached.",
            ),
            (
                "Good morning team, new line the build is green.",
                "Good morning team,\nThe build is green.",
            ),
            // Lab F91: no comma said or written, none added.
            (
                "Dear team new line the release is ready.",
                "Dear team\nThe release is ready.",
            ),
            ("Hello, new line iPhone works.", "Hello\niPhone works."),
            (
                "Buy milk, new line hi Sam, new line call mom.",
                "Buy milk\nHi Sam\nCall mom.",
            ),
        ] {
            assert_eq!(format_layout(spoken), written, "{spoken}");
        }
    }

    #[test]
    fn a_spoken_comma_before_a_layout_command_stays() {
        assert_eq!(
            apply_technical_formatting_with("Hi Sam, new line thanks for the update.", true),
            "Hi Sam,\nThanks for the update."
        );
        assert_eq!(
            apply_technical_formatting_with("Sam said, new line thanks for the update.", false),
            "Sam said\nThanks for the update."
        );
        assert_eq!(
            layout_command_starts("Hi new line there. Start a new line of cars."),
            vec![3]
        );
    }

    #[test]
    fn numbered_lists_survive_the_other_formatting() {
        assert_eq!(
            apply_technical_formatting(
                "Steps number one edit index dot ts number two check the ci cd pipeline"
            ),
            "Steps:\n1. Edit index.ts\n2. Check the CI/CD pipeline"
        );
    }

    #[test]
    fn bullet_points_make_a_list() {
        for (spoken, written) in [
            (
                "Shopping list. Bullet point milk. Bullet point eggs.",
                "Shopping list.\n- Milk\n- Eggs",
            ),
            ("Bullet point milk bullet point eggs", "- Milk\n- Eggs"),
            (
                "To do: new bullet. Call the bank. New bullet, book the flight.",
                "To do:\n- Call the bank\n- Book the flight",
            ),
            ("Bullet point. Bullet point milk.", "- Milk"),
            ("Milk. Bullet point.", "Milk."),
        ] {
            assert_eq!(format_layout(spoken), written, "{spoken}");
        }
        // The rest of the formatter leaves the list alone.
        assert_eq!(
            apply_technical_formatting(
                "Steps. Bullet point run npm install. Bullet point minus m flag."
            ),
            "Steps.
- Run npm install
- -m flag"
        );
    }

    #[test]
    fn layout_words_in_prose_stay() {
        for prose in [
            "The first bullet point says it all.",
            "Read the bullet point list again.",
            "Each bullet point is short.",
            "Start a new paragraph of text.",
            "Insert a newline character here.",
            "Bullet points are fine.",
        ] {
            assert_eq!(format_layout(prose), prose);
        }
    }

    #[test]
    fn test_prose_false_positive_protections() {
        assert_eq!(
            apply_technical_formatting("We need to control a few variables."),
            "We need to control a few variables."
        );
        assert_eq!(
            apply_technical_formatting("A new line of products was released."),
            "A new line of products was released."
        );
        assert_eq!(
            apply_technical_formatting("There was a shift in our strategy."),
            "There was a shift in our strategy."
        );
        assert_eq!(
            apply_technical_formatting("Add a dash of salt."),
            "Add a dash of salt."
        );
        assert_eq!(
            apply_technical_formatting("10 minus 5 is 5."),
            "10 minus 5 is 5."
        );
    }

    /// Ordinary sentences must come out exactly as recognized.
    #[test]
    fn test_prose_is_left_alone() {
        for prose in [
            "The option I prefer is the second one.",
            "We have an option a lot of people like.",
            "I have no control I can use here.",
            "Let's go with option 2, not option 1.",
            "Choose option B.",
            "The night shift I worked was long.",
            "He works the shift 9 to 5.",
            "Windows 11 is installed but Windows 8 is not.",
            "I use Windows a lot.",
            "On Windows I use Edge.",
            "We win a lot.",
            "The command I ran failed.",
            "The meta tab is open.",
            "Who is in control home or away?",
            "Ten minus five is five.",
            "The temperature is minus five degrees.",
            "Add a minus sign before the number.",
            "x minus y is ten.",
            "The dash cam recorded it.",
            "He made a mad dash home.",
            "Use snake case for the column names.",
            "We prefer camel case in this file.",
            "Snake case is better.",
            "We should add a new line to the file.",
            "We need a new line item in the budget.",
            "Use an arrow function here.",
            "The logical and operator short circuits.",
            "It is logical and simple.",
            "Optional chaining is useful.",
            "My friend Ram called.",
            "She will not use the dot app.",
        ] {
            assert_eq!(apply_technical_formatting(prose), prose);
        }
    }

    #[test]
    fn test_cued_commands_still_format() {
        assert_eq!(
            apply_technical_formatting("Press control a, then control c."),
            "Press Ctrl + A, then Ctrl + C."
        );
        assert_eq!(
            apply_technical_formatting("Hit option 2 or press shift delete."),
            "Hit Option + 2 or press Shift + Delete."
        );
        assert_eq!(
            apply_technical_formatting("Use command plus a here."),
            "Use Cmd + A here."
        );
        assert_eq!(
            apply_technical_formatting("Run tar minus xvf now."),
            "Run tar -xvf now."
        );
        assert_eq!(
            apply_technical_formatting("If a double equals b logical or c"),
            "If a == b || c"
        );
        assert_eq!(
            apply_technical_formatting("Use camel case on click and camel case is valid."),
            "Use onClick and isValid."
        );
    }

    #[test]
    fn test_casing_with_repeated_words_does_not_duplicate_text() {
        assert_eq!(
            apply_technical_formatting("snake case user id use here"),
            "user_id_use here"
        );
        assert_eq!(
            apply_technical_formatting("camel case get data a data"),
            "getDataAData"
        );
    }

    /// Every English acceptance fixture in the lab's test-cases.md, as the model writes it.
    #[test]
    fn test_acceptance_fixtures_are_left_alone() {
        for fixture in [
            "Please move the planning call to Thursday at 3:30, not Friday.",
            "The estimate is 12.5%, and the budget is 2000 rupees.",
            "We should review PostgreSQL, Kubernetes, and the REST API before release.",
            "Please move the meeting to tomorrow, and do not deploy today. First test the API on staging.",
            "Use version 2.1, not 2.10. The timeout is 15 milliseconds.",
            "Akshat will review the pull request after the integration tests pass.",
            "Use OAuth with a JWT, and store session data in Redis.",
            "Use Python, PyTorch, and NumPy, and run the FastAPI service in Docker.",
            "Open a pull request on GitHub and check the CI/CD pipeline.",
            "The API returned HTTP 429. Set the retry timeout to 500 milliseconds.",
        ] {
            assert_eq!(apply_technical_formatting(fixture), fixture);
        }
    }

    // Kinds of sentences found in the everyday sentences of tatoeba.org.
    #[test]
    fn everyday_words_are_not_made_technical() {
        for text in [
            "The ram ran across the field.",
            "I'm at home.com now.",
            "The rest is up to you.",
            "He left the U.S. in May.",
        ] {
            assert_eq!(apply_technical_formatting(text), text, "{text}");
        }
        for (spoken, written) in [
            (
                "Send it to sales at acme dot com.",
                "Send it to sales@acme.com.",
            ),
            (
                "Reach us at info at acme dot io.",
                "Reach us at info@acme.io.",
            ),
            (
                "The laptop has 16 GB of ram.",
                "The laptop has 16 GB of RAM.",
            ),
        ] {
            assert_eq!(apply_technical_formatting(spoken), written, "{spoken}");
        }
    }
}
