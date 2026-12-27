use natural::phonetics::soundex;
use once_cell::sync::Lazy;
use regex::Regex;
use std::collections::HashSet;
use strsim::levenshtein;

/// Common English words, lowercase with inflections (ESDB size 35; the file's
/// header holds its source and licence notice).
static COMMON_WORDS: Lazy<HashSet<&'static str>> = Lazy::new(|| {
    include_str!("common_words.txt")
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect()
});

/// Whether a lowercase word is a common English word.
pub(crate) fn is_common_word(word: &str) -> bool {
    COMMON_WORDS.contains(word)
}

/// Whether a fuzzy match would turn a common English word the recognizer
/// wrote into a different term ("queen" -> "Qwen"). Such words stay; fixing
/// only the case ("parakeet" -> "Parakeet") is still allowed, and a Word
/// Replacement can still rewrite the word on purpose.
fn rewrites_common_word(word: &str, replacement: &str) -> bool {
    let key = build_match_key(word);
    key != build_match_key(replacement) && COMMON_WORDS.contains(key.as_str())
}

/// Small words that glue a sentence together. A term heard in pieces is never
/// one of these plus another everyday word ("pie torch" is, "rest of" is not).
const GLUE_WORDS: &[&str] = &[
    "a", "an", "the", "of", "to", "in", "on", "at", "by", "for", "from", "with", "up", "off",
    "out", "and", "or", "but", "if", "as", "so", "is", "it", "be", "was", "are", "has", "had",
    "do", "not", "all", "i", "he", "we", "you", "me", "my", "us",
];

/// Whether a fuzzy match would turn everyday words into a term: one common
/// word, or several of them with a small word the term does not have ("the rest
/// of the files" -> "the REST API the files"). The same letters may still join
/// up ("in design" -> "InDesign").
fn rewrites_common_words(words: &[&str], replacement: &str) -> bool {
    if let [word] = words {
        return rewrites_common_word(word, replacement);
    }
    let keys: Vec<String> = words.iter().map(|word| build_match_key(word)).collect();
    keys.concat() != build_match_key(replacement)
        && keys
            .iter()
            .all(|key| COMMON_WORDS.contains(key.as_str()) || GLUE_WORDS.contains(&key.as_str()))
        && keys.iter().any(|key| {
            GLUE_WORDS.contains(&key.as_str())
                && !replacement
                    .split_whitespace()
                    .any(|word| build_match_key(word) == *key)
        })
}

/// Builds an n-gram string by cleaning and concatenating words
///
/// Strips punctuation from each word, lowercases, and joins without spaces.
/// This allows matching "Charge B" against "ChargeBee".
fn build_ngram(words: &[&str]) -> String {
    words
        .iter()
        .map(|w| build_match_key(w))
        .collect::<Vec<_>>()
        .concat()
}

fn build_match_key(word: &str) -> String {
    word.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

struct CustomWordMatchKey {
    word_index: usize,
    key: String,
}

fn build_custom_word_match_keys(word: &str, word_index: usize) -> Vec<CustomWordMatchKey> {
    let primary_key = build_match_key(word);
    let mut keys = Vec::with_capacity(2);

    // The fallback matcher is intentionally limited to ASCII terms. Its
    // whitespace tokenization and Soundex scoring are not suitable for CJK
    // scripts. Unicode custom words remain available to models that accept
    // them as native decode prompts; they are simply skipped by this fallback.
    if is_supported_fuzzy_key(&primary_key) {
        keys.push(CustomWordMatchKey {
            word_index,
            key: primary_key.clone(),
        });
    }

    if word.contains('&') {
        let expanded_key = build_match_key(&word.replace('&', " and "));
        if is_supported_fuzzy_key(&expanded_key) && expanded_key != primary_key {
            keys.push(CustomWordMatchKey {
                word_index,
                key: expanded_key,
            });
        }
    }

    keys
}

fn is_supported_fuzzy_key(key: &str) -> bool {
    !key.is_empty() && key.chars().all(|c| c.is_ascii_alphanumeric())
}

fn supports_soundex(key: &str) -> bool {
    !key.is_empty() && key.chars().all(|c| c.is_ascii_alphabetic())
}

/// Soundex, with first letters that sound the same counted as one: Soundex
/// keeps the first letter as written, so "Cuba Ernets" never sounded like
/// "Kubernetes". A first vowel counts as any vowel, since an unstressed one is
/// heard loosely ("Alama" for "Ollama", "Ukshut" for "Akshat"). Keys are
/// lowercase.
pub(crate) fn sounds_alike(a: &str, b: &str) -> bool {
    fn canonical(key: &str) -> String {
        let mut chars = key.chars();
        let first = match chars.next() {
            Some('k' | 'q') => 'c',
            Some('z') => 's',
            Some('j') => 'g',
            Some('e' | 'i' | 'o' | 'u') => 'a',
            Some(c) => c,
            None => return String::new(),
        };
        std::iter::once(first).chain(chars).collect()
    }
    soundex(&canonical(a), &canonical(b))
}

/// Finds the best matching custom word for a candidate string
///
/// Uses Levenshtein distance and Soundex phonetic matching to find
/// the best match above the given threshold.
///
/// # Arguments
/// * `candidate` - The cleaned/lowercased candidate string to match
/// * `custom_words` - Original custom words (for returning the replacement)
/// * `custom_word_match_keys` - Normalized custom-word keys for comparison
/// * `threshold` - Maximum similarity score to accept
///
/// # Returns
/// The best matching custom word and its score, if any match was found
fn find_best_match<'a>(
    candidate: &str,
    custom_words: &'a [String],
    custom_word_match_keys: &[CustomWordMatchKey],
    threshold: f64,
) -> Option<(&'a String, f64)> {
    if !is_supported_fuzzy_key(candidate) || candidate.chars().count() > 50 {
        return None;
    }

    let mut best_match: Option<&String> = None;
    let mut best_score = f64::MAX;

    for custom_word_key in custom_word_match_keys {
        // Skip if lengths are too different (optimization + prevents over-matching)
        // Use percentage-based check: max 25% length difference (prevents n-grams from
        // matching significantly shorter custom words, e.g., "openaigpt" vs "openai")
        let candidate_len = candidate.chars().count();
        let custom_word_len = custom_word_key.key.chars().count();
        let len_diff = candidate_len.abs_diff(custom_word_len) as f64;
        let max_len = candidate_len.max(custom_word_len) as f64;
        let max_allowed_diff = (max_len * 0.25).max(2.0); // At least 2 chars difference allowed
        if len_diff > max_allowed_diff {
            continue;
        }

        // Calculate Levenshtein distance (normalized by length)
        let levenshtein_dist = levenshtein(candidate, &custom_word_key.key);
        let levenshtein_score = if max_len > 0.0 {
            levenshtein_dist as f64 / max_len
        } else {
            1.0
        };

        // Soundex is an English/ASCII phonetic algorithm. Numeric terms can
        // still use edit distance, but must not receive a phonetic boost.
        let phonetic_match = supports_soundex(candidate)
            && supports_soundex(&custom_word_key.key)
            && sounds_alike(candidate, &custom_word_key.key);

        // Combine scores: favor phonetic matches, but also consider string similarity
        let combined_score = if phonetic_match {
            levenshtein_score * 0.3 // Give significant boost to phonetic matches
        } else {
            levenshtein_score
        };

        // Accept if the score is good enough (configurable threshold)
        if combined_score < threshold && combined_score < best_score {
            best_match = Some(&custom_words[custom_word_key.word_index]);
            best_score = combined_score;
        }
    }

    best_match.map(|m| (m, best_score))
}

/// Applies custom word corrections to transcribed text using fuzzy matching
///
/// This function corrects words in the input text by finding the best matches
/// from a list of custom words using a combination of:
/// - Levenshtein distance for string similarity
/// - Soundex phonetic matching for pronunciation similarity
/// - N-gram matching for multi-word speech artifacts (e.g., "Charge B" -> "ChargeBee")
///
/// # Arguments
/// * `text` - The input text to correct
/// * `custom_words` - List of custom words to match against
/// * `threshold` - Maximum similarity score to accept (0.0 = exact match, 1.0 = any match)
///
/// # Returns
/// The corrected text with custom words applied
pub fn apply_custom_words(text: &str, custom_words: &[String], threshold: f64) -> String {
    if custom_words.is_empty() {
        return text.to_string();
    }

    // Pre-compute normalized comparison keys to avoid repeated allocations.
    let custom_word_match_keys: Vec<CustomWordMatchKey> = custom_words
        .iter()
        .enumerate()
        .flat_map(|(index, word)| build_custom_word_match_keys(word, index))
        .collect();

    let words: Vec<&str> = text.split_whitespace().collect();
    let mut result = Vec::new();
    let mut i = 0;

    while i < words.len() {
        let mut best_match: Option<(usize, &String, f64)> = None;

        // Consider n-grams up to three words and choose the closest match. A
        // longest-first match can consume a following ordinary word when both
        // candidates happen to share a Soundex code (for example,
        // "Charge B, che" matching "ChargeBee").
        for n in (1..=3).rev() {
            if i + n > words.len() {
                continue;
            }

            let ngram_words = &words[i..i + n];
            // Do not consume across a punctuation boundary. In
            // "Charge B, che", the comma closes the candidate at "B,".
            if ngram_words[..n.saturating_sub(1)]
                .iter()
                .any(|word| !extract_punctuation(word).1.is_empty())
            {
                continue;
            }
            let ngram = build_ngram(ngram_words);

            if let Some((replacement, score)) =
                find_best_match(&ngram, custom_words, &custom_word_match_keys, threshold)
            {
                if rewrites_common_words(ngram_words, replacement) {
                    continue;
                }
                let is_better = best_match
                    .as_ref()
                    .is_none_or(|(_, _, best_score)| score < *best_score);
                if is_better {
                    best_match = Some((n, replacement, score));
                }
            }
        }

        if let Some((n, replacement, score)) = best_match {
            let ngram_words = &words[i..i + n];
            // A loose match must not swallow an ordinary word before a better
            // match for the same term ("a post-Gree SQL" -> "a PostgreSQL").
            let better_suffix = (1..n).any(|offset| {
                let suffix = &ngram_words[offset..];
                find_best_match(
                    &build_ngram(suffix),
                    custom_words,
                    &custom_word_match_keys,
                    threshold,
                )
                .is_some_and(|(suffix_word, suffix_score)| {
                    suffix_word == replacement
                        && suffix_score < score
                        && !rewrites_common_words(suffix, suffix_word)
                })
            });
            if better_suffix {
                result.push(words[i].to_string());
                i += 1;
                continue;
            }
            // Extract punctuation from first and last words of the n-gram.
            let (prefix, _) = extract_punctuation(ngram_words[0]);
            let (_, suffix) = extract_punctuation(ngram_words[n - 1]);

            // Preserve case from first word.
            let corrected = preserve_case_pattern(ngram_words[0], replacement);

            result.push(format!("{}{}{}", prefix, corrected, suffix));
            i += n;
        } else {
            result.push(words[i].to_string());
            i += 1;
        }
    }

    result.join(" ")
}

/// Preserves the case pattern of the original word when applying a replacement
fn preserve_case_pattern(original: &str, replacement: &str) -> String {
    if original.chars().all(|c| c.is_uppercase()) {
        replacement.to_uppercase()
    } else if original.chars().next().is_some_and(|c| c.is_uppercase()) {
        let mut chars: Vec<char> = replacement.chars().collect();
        if let Some(first_char) = chars.get_mut(0) {
            *first_char = first_char.to_uppercase().next().unwrap_or(*first_char);
        }
        chars.into_iter().collect()
    } else {
        replacement.to_string()
    }
}

/// Extracts punctuation prefix and suffix from a word
fn extract_punctuation(word: &str) -> (&str, &str) {
    // String slices use byte offsets. Derive both boundaries from char_indices
    // so multibyte punctuation such as `。` and `「」` can never be split.
    let prefix_end = word
        .char_indices()
        .find(|(_, c)| c.is_alphanumeric())
        .map(|(index, _)| index)
        .unwrap_or(word.len());
    let suffix_start = word
        .char_indices()
        .rev()
        .find(|(_, c)| c.is_alphanumeric())
        .map(|(index, c)| index + c.len_utf8())
        .unwrap_or(0);

    let prefix = if prefix_end > 0 {
        &word[..prefix_end]
    } else {
        ""
    };

    let suffix = if suffix_start < word.len() {
        &word[suffix_start..]
    } else {
        ""
    };

    (prefix, suffix)
}

/// Evidence for the language of the text being cleaned.
///
/// This intentionally describes the transcription output, not Handy's UI
/// language. Unknown output languages fail closed: built-in filler removal is
/// skipped rather than applying a language profile speculatively.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OutputLanguageEvidence {
    UserSelected(String),
    ModelConstrained(String),
    /// The transcription model itself identified the language (audio-based
    /// LID, e.g. Whisper in auto mode).
    ModelDetected(String),
    /// Detected from the transcribed text with high confidence, constrained to
    /// the model's supported languages. Weakest accepted evidence.
    TextDetected(String),
    TranslatedToEnglish,
    Unknown,
}

impl OutputLanguageEvidence {
    pub(crate) fn language(&self) -> Option<&str> {
        match self {
            Self::UserSelected(language)
            | Self::ModelConstrained(language)
            | Self::ModelDetected(language)
            | Self::TextDetected(language) => Some(language),
            Self::TranslatedToEnglish => Some("en"),
            Self::Unknown => None,
        }
    }
}

/// Filler tokens that are not lexical words in any language Handy's models can
/// output, so removing them cannot corrupt text regardless of the (possibly
/// unknown) output language. Kept deliberately conservative: anything that is a
/// real word somewhere ("um" pt/de, "ha" es, "ah"/"eh" interjections, "mm"
/// millimetres) belongs in the language-gated lists instead.
const UNIVERSAL_FILLER_WORDS: &[&str] = &[
    "uh", "uhm", "umm", "uhh", "uhhh", "ehh", "ehm", "ahm", "hmm", "hm", "mmm", "хм", "ммм",
];

/// Filler words that are only safe to remove with evidence for the output
/// language, because the same token is a real word elsewhere (e.g. Portuguese
/// "um" = "a/an", German "um" = "at/around", Spanish "ha" = "has").
fn gated_filler_words_for_language(lang: &str) -> &'static [&'static str] {
    let base_lang = lang.split(&['-', '_'][..]).next().unwrap_or(lang);

    match base_lang {
        "en" => &["um", "ah", "eh"],
        "de" => &["äh", "ähm"],
        "fr" => &["euh"],
        _ => &[],
    }
}

static MULTI_SPACE_PATTERN: Lazy<Regex> = Lazy::new(|| Regex::new(r"\s{2,}").unwrap());

/// Collapses repeated words (3+ repetitions) to a single instance.
/// E.g., "wh wh wh wh" -> "wh", "I I I I" -> "I"
fn collapse_stutters(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.is_empty() {
        return text.to_string();
    }

    let mut result: Vec<&str> = Vec::new();
    let mut i = 0;

    while i < words.len() {
        let word = words[i];
        let word_lower = word.to_lowercase();

        if word_lower.chars().all(|c| c.is_alphabetic()) {
            // Count consecutive repetitions (case-insensitive)
            let mut count = 1;
            while i + count < words.len() && words[i + count].to_lowercase() == word_lower {
                count += 1;
            }

            // If 3+ repetitions, collapse to single instance
            if count >= 3 {
                result.push(word);
                i += count;
            } else {
                result.push(word);
                i += 1;
            }
        } else {
            result.push(word);
            i += 1;
        }
    }

    result.join(" ")
}

/// Whether a word appended to `kept` would open a sentence: nothing but
/// whitespace so far, or the last visible character ends a sentence.
fn opens_sentence(kept: &str) -> bool {
    kept.trim_end()
        .chars()
        .next_back()
        .is_none_or(|c| matches!(c, '.' | '!' | '?' | '…'))
}

/// Appends `segment` to `kept`. While `capital_owed` is set, the first
/// alphanumeric character of `segment` is uppercased and the debt is settled.
fn push_restoring_capital(kept: &mut String, segment: &str, capital_owed: &mut bool) {
    if *capital_owed {
        if let Some((index, first)) = segment.char_indices().find(|(_, c)| c.is_alphanumeric()) {
            *capital_owed = false;
            kept.push_str(&segment[..index]);
            kept.extend(first.to_uppercase());
            kept.push_str(&segment[index + first.len_utf8()..]);
            return;
        }
    }
    kept.push_str(segment);
}

/// Deletes every match of one filler pattern. A capitalized filler that opened
/// a sentence hands its capital to the word that takes its place, so
/// "Um, so I think" becomes "So I think" rather than "so I think".
fn remove_filler_matches(text: &str, pattern: &Regex) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut resume = 0;
    let mut capital_owed = false;

    for filler in pattern.find_iter(text) {
        push_restoring_capital(&mut kept, &text[resume..filler.start()], &mut capital_owed);
        let capitalized = filler.as_str().starts_with(char::is_uppercase);
        capital_owed |= capitalized && opens_sentence(&kept);
        resume = filler.end();
    }
    push_restoring_capital(&mut kept, &text[resume..], &mut capital_owed);

    kept
}

/// Removes filler words from transcription output when enabled.
///
/// Built-in removal is two-tiered: [`UNIVERSAL_FILLER_WORDS`] apply regardless
/// of language evidence, while [`gated_filler_words_for_language`] tokens are
/// only removed when the output language is known. A custom list is an
/// explicit user override and replaces both tiers without requiring language
/// evidence. `Some(empty vec)` disables removal, preserving the legacy
/// power-user setting. The master toggle takes precedence over both built-in
/// and custom lists.
///
/// # Arguments
/// * `text` - The raw transcription text to filter
/// * `language` - Evidence for the language of the transcription output
/// * `custom_filler_words` - Optional user-provided filler word list. `Some(vec)` overrides
///   language defaults; `Some(empty vec)` disables filtering; `None` uses language defaults.
/// * `enabled` - Whether filler-word removal is enabled
///
/// # Returns
/// The text with configured filler words removed
pub fn remove_filler_words(
    text: &str,
    language: &OutputLanguageEvidence,
    custom_filler_words: &Option<Vec<String>>,
    enabled: bool,
) -> String {
    if !enabled {
        return text.to_string();
    }

    // Build filler patterns from custom list or the built-in tiers
    let patterns: Vec<Regex> = match custom_filler_words {
        Some(words) => words
            .iter()
            .filter_map(|word| Regex::new(&format!(r"(?i)\b{}\b[,.]?", regex::escape(word))).ok())
            .collect(),
        None => UNIVERSAL_FILLER_WORDS
            .iter()
            .chain(
                language
                    .language()
                    .map(gated_filler_words_for_language)
                    .unwrap_or_default(),
            )
            .map(|word| Regex::new(&format!(r"(?i)\b{}\b[,.]?", regex::escape(word))).unwrap())
            .collect(),
    };

    // Remove filler words
    let mut filtered = text.to_string();
    for pattern in &patterns {
        filtered = remove_filler_matches(&filtered, pattern);
    }

    filtered
}

/// Applies non-filler transcription cleanup.
///
/// Kept separate from [`remove_filler_words`] so disabling filler deletion
/// does not also disable the existing repeated-word and whitespace cleanup.
pub fn normalize_transcription_output(text: &str) -> String {
    let mut normalized = collapse_stutters(text);

    // Clean up multiple spaces to single space
    normalized = MULTI_SPACE_PATTERN
        .replace_all(&normalized, " ")
        .to_string();

    // Trim leading/trailing whitespace
    normalized.trim().to_string()
}

/// Ends an English sentence the recognizer left open with a period.
///
/// The recognizer drops the final period on some clips. A period is added only
/// when the text is at least three words and ends in a letter or digit (or a
/// closing quote after one: `read "no parking".`), so short entries (a name, a
/// search, "Thanks") and endings that look like code, a file, a link or a
/// shortcut stay as spoken. An email address ends a sentence like a word
/// ("Send it to priya@gmail.com."), as the recognizer itself writes it.
pub fn ensure_final_period(text: &str) -> String {
    let trimmed = text.trim_end();
    let Some(last) = trimmed.trim_end_matches('"').chars().last() else {
        return text.to_string();
    };
    if !last.is_alphanumeric() || trimmed.split_whitespace().count() < 3 {
        return text.to_string();
    }
    // A spoken list ends with an item, which has no period.
    if trimmed.rsplit('\n').next().is_some_and(|line| {
        line.starts_with("- ")
            || line.split_once(". ").is_some_and(|(number, _)| {
                !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())
            })
    }) {
        return text.to_string();
    }
    let last_word = trimmed.split_whitespace().last().unwrap_or_default();
    if is_email_address(last_word) {
        return format!("{trimmed}.");
    }
    let looks_technical = last_word.starts_with('-')
        || last_word.contains(['/', '\\', '_', '@', '`', '=', '#', '+', '<', '>', '*'])
        || last_word
            .rsplit_once('.')
            .is_some_and(|(_, ext)| ext.chars().all(|c| c.is_ascii_alphabetic()));
    if looks_technical {
        return text.to_string();
    }
    format!("{trimmed}.")
}

/// "name@example.com": a local part, then a domain with a dot and a
/// letters-only ending of two or more ("a@b" and "@team" are not).
fn is_email_address(word: &str) -> bool {
    let Some((local, domain)) = word.split_once('@') else {
        return false;
    };
    let Some((host, ending)) = domain.rsplit_once('.') else {
        return false;
    };
    !local.is_empty()
        && local
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '+' | '-'))
        && !host.is_empty()
        && !host.starts_with('.')
        && !host.ends_with('.')
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
        && ending.len() >= 2
        && ending.chars().all(|c| c.is_ascii_alphabetic())
}

/// Applies exact phrase fixes such as "Cuba Ernets" → "Kubernetes".
///
/// Matching ignores case, needs whole words, and lets the spoken words be
/// split by any spaces or hyphens ("cuba-ernets" matches too). Longer phrases
/// run first so a short rule cannot break a longer one. The replacement is
/// written exactly as given.
pub fn apply_word_replacements<S: AsRef<str>>(text: &str, rules: &[(S, S)]) -> String {
    let mut ordered: Vec<(&str, &str)> = rules
        .iter()
        .map(|(from, to)| {
            (
                AsRef::<str>::as_ref(from).trim(),
                AsRef::<str>::as_ref(to).trim(),
            )
        })
        .filter(|(from, _)| !from.is_empty())
        .collect();
    ordered.sort_by_key(|(from, _)| std::cmp::Reverse(from.chars().count()));

    let mut result = text.to_string();
    for (from, to) in ordered {
        let words: Vec<String> = from
            .split(|c: char| c.is_whitespace() || c == '-')
            .filter(|word| !word.is_empty())
            .map(regex::escape)
            .collect();
        if words.is_empty() {
            continue;
        }
        let starts_word = from.chars().next().is_some_and(char::is_alphanumeric);
        let ends_word = from.chars().last().is_some_and(char::is_alphanumeric);
        let pattern = format!(
            r"(?i){}{}{}",
            if starts_word { r"\b" } else { "" },
            words.join(r"[\s\-]+"),
            if ends_word { r"\b" } else { "" },
        );
        if let Ok(matcher) = Regex::new(&pattern) {
            result = matcher
                .replace_all(&result, regex::NoExpand(to))
                .into_owned();
        }
    }
    result
}

// Hesitations a cue may be wrapped in ("Um, my address.").
const CUE_HESITATIONS: &[&str] = &["um", "uh", "uhm", "umm", "er", "erm", "ah", "hmm", "mm"];

/// A snippet cue as compared: lowercase letters and digits, one space
/// between words, hesitations left out.
pub fn cue_key(text: &str) -> String {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .filter(|word| !CUE_HESITATIONS.contains(&word.as_str()))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Whether a snippet with this cue may expand inside a longer dictation:
/// only cues of two or more words, so a common word never fires by accident.
pub fn cue_can_be_inline(cue: &str) -> bool {
    cue_key(cue)
        .split(' ')
        .filter(|word| !word.is_empty())
        .count()
        >= 2
}

/// The saved text when a whole dictation is only a snippet's cue ("My
/// address." → the address), ignoring case, punctuation and hesitations.
/// The first snippet with that cue wins.
pub fn match_snippet<'a>(
    text: &str,
    snippets: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> Option<&'a str> {
    let said = cue_key(text);
    if said.is_empty() {
        return None;
    }
    snippets
        .into_iter()
        .find(|(cue, saved)| !saved.trim().is_empty() && cue_key(cue) == said)
        .map(|(_, saved)| saved)
}

/// Fills the fields a snippet's saved text can hold, at the moment it is
/// written: `{date}` "December 14, 2026", `{day}` "Monday", `{time}`
/// "3:05 PM" and `{isodate}` "2026-12-14". Anything else in braces stays.
pub fn fill_snippet_fields(saved: &str, now: chrono::NaiveDateTime) -> String {
    if !saved.contains('{') {
        return saved.to_string();
    }
    [
        ("{date}", "%B %-d, %Y"),
        ("{day}", "%A"),
        ("{time}", "%-I:%M %p"),
        ("{isodate}", "%Y-%m-%d"),
    ]
    .iter()
    .fold(saved.to_string(), |text, (field, format)| {
        if text.contains(field) {
            text.replace(field, &now.format(format).to_string())
        } else {
            text
        }
    })
}

/// Replaces each inline snippet's cue inside the text with its saved text.
/// Cues need two or more words; the words match whole, ignoring case and
/// commas or spaces between them. Returns how many cues were expanded.
pub fn expand_inline_snippets<'a>(
    text: &str,
    snippets: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> (String, usize) {
    let mut out = text.to_string();
    let mut expanded = 0;
    for (cue, saved) in snippets {
        let key = cue_key(cue);
        let words: Vec<&str> = key.split(' ').collect();
        if words.len() < 2 || saved.trim().is_empty() {
            continue;
        }
        let pattern = format!(
            r"(?i)\b{}\b",
            words
                .iter()
                .map(|word| regex::escape(word))
                .collect::<Vec<_>>()
                .join(r"[\s,]+")
        );
        let Ok(cue_pattern) = Regex::new(&pattern) else {
            continue;
        };
        let found = cue_pattern.find_iter(&out).count();
        if found > 0 {
            expanded += found;
            out = cue_pattern
                .replace_all(&out, regex::NoExpand(saved))
                .into_owned();
        }
    }
    (out, expanded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snippet_fields_fill_with_the_date_and_time() {
        let now = chrono::NaiveDate::from_ymd_opt(2026, 3, 9)
            .and_then(|day| day.and_hms_opt(15, 5, 0))
            .expect("date");
        assert_eq!(
            fill_snippet_fields("Sent {day}, {date} at {time} ({isodate})", now),
            "Sent Monday, March 9, 2026 at 3:05 PM (2026-03-09)"
        );
        assert_eq!(
            fill_snippet_fields("{name} {DATE} {date", now),
            "{name} {DATE} {date"
        );
        assert_eq!(fill_snippet_fields("no fields", now), "no fields");
    }

    #[test]
    fn inline_snippets_expand_whole_multi_word_cues() {
        let snippets = [
            ("my address", "1 Main Street, Springfield"),
            ("sig", "Best, Sam"),
            ("booking link", "https://example.com/book?a=$1"),
        ];
        let (text, count) =
            expand_inline_snippets("Send it to my address. My, address works too.", snippets);
        assert_eq!(
            text,
            "Send it to 1 Main Street, Springfield. 1 Main Street, Springfield works too."
        );
        assert_eq!(count, 2);
        // One-word cues never expand inside a sentence; parts of words never match.
        assert_eq!(
            expand_inline_snippets("Add a sig here, mybooking links.", snippets),
            ("Add a sig here, mybooking links.".to_string(), 0)
        );
        // The saved text is written literally.
        assert_eq!(
            expand_inline_snippets("Use my booking link.", snippets).0,
            "Use my https://example.com/book?a=$1."
        );
    }

    #[test]
    fn only_cues_of_two_words_can_be_inline() {
        assert!(cue_can_be_inline("Booking link"));
        assert!(cue_can_be_inline("my, address!"));
        assert!(!cue_can_be_inline("sig"));
        // A hesitation is not a word of the cue.
        assert!(!cue_can_be_inline("um sig"));
        assert!(!cue_can_be_inline("  "));
    }

    #[test]
    fn snippets_match_only_a_whole_dictation_of_the_cue() {
        let snippets = [
            ("my address", "1 Main Street\nSpringfield"),
            ("sign off", "Thanks,\nSam"),
            ("empty", "  "),
        ];
        let find = |text: &str| match_snippet(text, snippets.iter().copied());
        assert_eq!(find("My address."), Some("1 Main Street\nSpringfield"));
        assert_eq!(find("Um, my  address!"), Some("1 Main Street\nSpringfield"));
        assert_eq!(find("Sign-off"), Some("Thanks,\nSam"));
        assert_eq!(find("Send it to my address."), None);
        assert_eq!(find("My address is new."), None);
        assert_eq!(find("Empty."), None);
        assert_eq!(find(""), None);
        assert_eq!(find("Um."), None);
    }

    #[test]
    fn word_replacements_fix_split_mishearings() {
        let rules = [("Cuba Ernets", "Kubernetes"), ("readies", "Redis")];
        assert_eq!(
            apply_word_replacements("Deploy it on cuba ernets with readies.", &rules),
            "Deploy it on Kubernetes with Redis."
        );
        assert_eq!(
            apply_word_replacements("Cuba-Ernets  cluster", &rules),
            "Kubernetes  cluster"
        );
    }

    #[test]
    fn word_replacements_need_whole_words_and_skip_empty_rules() {
        let rules = [("cat", "dog"), ("", "x"), ("  ", "y")];
        assert_eq!(
            apply_word_replacements("The cat sat on a category.", &rules),
            "The dog sat on a category."
        );
    }

    #[test]
    fn word_replacements_run_longer_phrases_first_and_write_text_literally() {
        let rules = [("Jon", "John"), ("Jon Smyth", "John Smith $1")];
        assert_eq!(
            apply_word_replacements("Jon Smyth and Jon", &rules),
            "John Smith $1 and John"
        );
    }

    /// Exercise the complete cleanup sequence with an explicitly selected
    /// language. Individual tests below predate the split between filler
    /// removal and non-filler normalization.
    fn filter_transcription_output(
        text: &str,
        language: &str,
        custom_filler_words: &Option<Vec<String>>,
    ) -> String {
        let language = OutputLanguageEvidence::UserSelected(language.to_string());
        let filtered = remove_filler_words(text, &language, custom_filler_words, true);
        normalize_transcription_output(&filtered)
    }

    #[test]
    fn final_period_closes_an_open_sentence() {
        assert_eq!(
            ensure_final_period("Water the beans on Saturday morning"),
            "Water the beans on Saturday morning."
        );
        assert_eq!(
            ensure_final_period("Move the call to Thursday at 3.30"),
            "Move the call to Thursday at 3.30."
        );
        assert_eq!(ensure_final_period("Pick option 2 "), "Pick option 2.");
        // Lab M14, F21 and F25: an email address at the end.
        assert_eq!(
            ensure_final_period("Send it to priya.sharma@gmail.com"),
            "Send it to priya.sharma@gmail.com."
        );
        assert_eq!(
            ensure_final_period("Write to ananya_k@outlook.com"),
            "Write to ananya_k@outlook.com."
        );
        // Lab F96: a spoken quote at the end.
        assert_eq!(
            ensure_final_period("The sign read \"no parking\""),
            "The sign read \"no parking\"."
        );
        assert_eq!(
            ensure_final_period(
                "Shopping list.
- Milk
- Eggs"
            ),
            "Shopping list.
- Milk
- Eggs"
        );
    }

    #[test]
    fn final_period_leaves_finished_short_and_technical_endings() {
        for text in [
            "Water the beans.",
            "Is it ready?",
            "That works!",
            "Send it to (Ravi)",
            "She said \"fine.\"",
            "Reply \"got it\".",
            "Thanks",
            "Kubernetes cluster",
            "Please open readme.md",
            "Check github.com",
            "Run it with --verbose",
            "Press Ctrl+Shift+P",
            "Set the user_id",
            "Email me at a@b",
            "Ping the channel @team",
            "Mail it to sales@acme.io.",
            "Use the pattern user@host.123",
            "Look in src/components",
            "Shopping list:\n- Milk\n- Eggs and bread",
            "Shopping list:\n1. Milk\n2. Eggs and bread",
            "",
        ] {
            assert_eq!(ensure_final_period(text), text, "{text:?}");
        }
    }

    #[test]
    fn test_apply_custom_words_exact_match() {
        let text = "hello world";
        let custom_words = vec!["Hello".to_string(), "World".to_string()];
        let result = apply_custom_words(text, &custom_words, 0.5);
        assert_eq!(result, "Hello World");
    }

    #[test]
    fn test_apply_custom_words_fuzzy_match() {
        let text = "helo wrold";
        let custom_words = vec!["hello".to_string(), "world".to_string()];
        let result = apply_custom_words(text, &custom_words, 0.5);
        assert_eq!(result, "hello world");
    }

    #[test]
    fn test_preserve_case_pattern() {
        assert_eq!(preserve_case_pattern("HELLO", "world"), "WORLD");
        assert_eq!(preserve_case_pattern("Hello", "world"), "World");
        assert_eq!(preserve_case_pattern("hello", "WORLD"), "WORLD");
    }

    #[test]
    fn test_extract_punctuation() {
        assert_eq!(extract_punctuation("hello"), ("", ""));
        assert_eq!(extract_punctuation("!hello?"), ("!", "?"));
        assert_eq!(extract_punctuation("...hello..."), ("...", "..."));
    }

    #[test]
    fn test_extract_punctuation_uses_unicode_boundaries() {
        assert_eq!(extract_punctuation("你好。"), ("", "。"));
        assert_eq!(extract_punctuation("「你好」"), ("「", "」"));
        assert_eq!(extract_punctuation("你好！"), ("", "！"));
    }

    #[test]
    fn test_empty_custom_words() {
        let text = "hello world";
        let custom_words = vec![];
        let result = apply_custom_words(text, &custom_words, 0.5);
        assert_eq!(result, "hello world");
    }

    #[test]
    fn test_filter_filler_words() {
        let text = "So uhm I was thinking uh about this";
        let result = filter_transcription_output(text, "en", &None);
        assert_eq!(result, "So I was thinking about this");
    }

    #[test]
    fn test_filter_filler_words_case_insensitive() {
        let text = "UHM this is UH a test";
        let result = filter_transcription_output(text, "en", &None);
        assert_eq!(result, "This is a test");
    }

    #[test]
    fn test_filter_filler_words_with_punctuation() {
        let text = "Well, uhm, I think, uh. that's right";
        let result = filter_transcription_output(text, "en", &None);
        assert_eq!(result, "Well, I think, that's right");
    }

    #[test]
    fn test_filter_cleans_whitespace() {
        let text = "Hello    world   test";
        let result = filter_transcription_output(text, "en", &None);
        assert_eq!(result, "Hello world test");
    }

    #[test]
    fn test_filter_trims() {
        let text = "  Hello world  ";
        let result = filter_transcription_output(text, "en", &None);
        assert_eq!(result, "Hello world");
    }

    #[test]
    fn test_filter_combined() {
        let text = "  Uhm, so I was, uh, thinking about this  ";
        let result = filter_transcription_output(text, "en", &None);
        assert_eq!(result, "So I was, thinking about this");
    }

    #[test]
    fn test_filter_leading_filler_keeps_sentence_capital() {
        let result = filter_transcription_output("Um, so I think we should ship it.", "en", &None);
        assert_eq!(result, "So I think we should ship it.");

        let result = filter_transcription_output("That works. Um, let me check.", "en", &None);
        assert_eq!(result, "That works. Let me check.");

        // Mid-sentence there is no capital to hand over.
        let result = filter_transcription_output("He said, Um, not today.", "en", &None);
        assert_eq!(result, "He said, not today.");
    }

    #[test]
    fn test_filter_preserves_valid_text() {
        let text = "This is a completely normal sentence.";
        let result = filter_transcription_output(text, "en", &None);
        assert_eq!(result, "This is a completely normal sentence.");
    }

    #[test]
    fn test_filter_stutter_collapse() {
        let text = "w wh wh wh wh wh wh wh wh wh why";
        let result = filter_transcription_output(text, "en", &None);
        assert_eq!(result, "w wh why");
    }

    #[test]
    fn test_filter_stutter_short_words() {
        let text = "I I I I think so so so so";
        let result = filter_transcription_output(text, "en", &None);
        assert_eq!(result, "I think so");
    }

    #[test]
    fn test_filter_stutter_longer_words() {
        let text = "Check data doc doc doc doc documentation.";
        let result = filter_transcription_output(text, "en", &None);
        assert_eq!(result, "Check data doc documentation.");
    }

    #[test]
    fn test_filter_stutter_mixed_case() {
        let text = "No NO no NO no";
        let result = filter_transcription_output(text, "en", &None);
        assert_eq!(result, "No");
    }

    #[test]
    fn test_filter_stutter_preserves_two_repetitions() {
        let text = "no no is fine";
        let result = filter_transcription_output(text, "en", &None);
        assert_eq!(result, "no no is fine");
    }

    #[test]
    fn test_filter_english_removes_um() {
        let text = "um I think um this is good";
        let result = filter_transcription_output(text, "en", &None);
        assert_eq!(result, "I think this is good");
    }

    #[test]
    fn test_filter_portuguese_preserves_um() {
        // "um" means "a/an" in Portuguese
        let text = "um gato bonito";
        let result = filter_transcription_output(text, "pt", &None);
        assert_eq!(result, "um gato bonito");
    }

    #[test]
    fn test_filter_spanish_preserves_ha() {
        // "ha" means "has" in Spanish
        let text = "ha sido un buen día";
        let result = filter_transcription_output(text, "es", &None);
        assert_eq!(result, "ha sido un buen día");
    }

    #[test]
    fn test_filter_language_code_with_region() {
        // "pt-BR" should normalize to "pt"
        let text = "um gato bonito";
        let result = filter_transcription_output(text, "pt-BR", &None);
        assert_eq!(result, "um gato bonito");
    }

    #[test]
    fn test_filter_custom_filler_words_override() {
        let custom = Some(vec!["okay".to_string(), "right".to_string()]);
        let text = "okay so I think right this works";
        let result = filter_transcription_output(text, "en", &custom);
        assert_eq!(result, "so I think this works");
    }

    #[test]
    fn test_filter_custom_filler_words_empty_disables() {
        let custom = Some(vec![]);
        let text = "So uhm I was thinking uh about this";
        let result = filter_transcription_output(text, "en", &custom);
        // No filler words removed since custom list is empty
        assert_eq!(result, "So uhm I was thinking uh about this");
    }

    #[test]
    fn test_filter_unknown_language_still_removes_universal_fillers() {
        let text = "uh I think uhm this works";
        let result = filter_transcription_output(text, "xx", &None);
        assert_eq!(result, "I think this works");
    }

    #[test]
    fn test_filter_unknown_language_does_not_remove_um() {
        let text = "um I think this works";
        let result = filter_transcription_output(text, "xx", &None);
        assert_eq!(result, "um I think this works");
    }

    #[test]
    fn test_filter_unknown_evidence_removes_universal_keeps_gated() {
        let filtered = remove_filler_words(
            "uhh bueno hmm creo que um ha llegado",
            &OutputLanguageEvidence::Unknown,
            &None,
            true,
        );
        assert_eq!(
            normalize_transcription_output(&filtered),
            "bueno creo que um ha llegado"
        );

        let cyrillic = remove_filler_words(
            "хм я думаю ммм это работает",
            &OutputLanguageEvidence::Unknown,
            &None,
            true,
        );
        assert_eq!(
            normalize_transcription_output(&cyrillic),
            "я думаю это работает"
        );
    }

    #[test]
    fn test_filter_german_gated_fillers_require_evidence() {
        let text = "äh ich glaube ähm das passt";

        let unknown = remove_filler_words(text, &OutputLanguageEvidence::Unknown, &None, true);
        assert_eq!(normalize_transcription_output(&unknown), text);

        let result = filter_transcription_output(text, "de", &None);
        assert_eq!(result, "ich glaube das passt");
    }

    #[test]
    fn test_filter_preserves_millimetre_unit() {
        // "mm" was removed from the filler lists because it eats units.
        let text = "the screw is 5 mm long";
        let result = filter_transcription_output(text, "en", &None);
        assert_eq!(result, "the screw is 5 mm long");
    }

    #[test]
    fn test_filter_detected_evidence_unlocks_gated_fillers() {
        let model = remove_filler_words(
            "um I think this works",
            &OutputLanguageEvidence::ModelDetected("en".to_string()),
            &None,
            true,
        );
        assert_eq!(normalize_transcription_output(&model), "I think this works");

        let text = remove_filler_words(
            "euh je pense que ça marche",
            &OutputLanguageEvidence::TextDetected("fr".to_string()),
            &None,
            true,
        );
        assert_eq!(
            normalize_transcription_output(&text),
            "je pense que ça marche"
        );
    }

    #[test]
    fn test_filter_master_toggle_disables_custom_and_builtin_removal() {
        let text = "um customword I think";
        let language = OutputLanguageEvidence::UserSelected("en".to_string());
        let custom = Some(vec!["customword".to_string()]);

        let result = remove_filler_words(text, &language, &custom, false);

        assert_eq!(result, text);
    }

    #[test]
    fn test_filter_custom_words_apply_without_language_evidence() {
        let custom = Some(vec!["customword".to_string()]);
        let text = "customword should be removed but um should remain";

        let filtered = remove_filler_words(text, &OutputLanguageEvidence::Unknown, &custom, true);
        let result = normalize_transcription_output(&filtered);

        assert_eq!(result, "should be removed but um should remain");
    }

    #[test]
    fn test_apply_custom_words_ngram_two_words() {
        let text = "il cui nome è Charge B, che permette";
        let custom_words = vec!["ChargeBee".to_string()];
        let result = apply_custom_words(text, &custom_words, 0.5);
        assert!(result.contains("ChargeBee,"), "unexpected result: {result}");
        assert!(!result.contains("Charge B"));
    }

    #[test]
    fn test_apply_custom_words_ngram_three_words() {
        let text = "use Chat G P T for this";
        let custom_words = vec!["ChatGPT".to_string()];
        let result = apply_custom_words(text, &custom_words, 0.5);
        assert!(result.contains("ChatGPT"));
    }

    #[test]
    fn test_apply_custom_words_prefers_longer_ngram() {
        let text = "Open AI GPT model";
        let custom_words = vec!["OpenAI".to_string(), "GPT".to_string()];
        let result = apply_custom_words(text, &custom_words, 0.5);
        assert_eq!(result, "OpenAI GPT model");
    }

    #[test]
    fn test_apply_custom_words_preserves_article_before_split_technical_term() {
        let words = vec![
            "PostgreSQL".to_string(),
            "Kubernetes".to_string(),
            "REST API".to_string(),
        ];
        assert_eq!(
            apply_custom_words(
                "We should review a post-Gree SQL Kubernetes and the REST API before release",
                &words,
                0.18
            ),
            "We should review a PostgreSQL Kubernetes and the REST API before release"
        );
    }

    /// The recognizer's actual output for the lab's E03, E08 and vocabulary clips.
    #[test]
    fn test_apply_custom_words_first_letters_that_sound_alike() {
        let words = vec![
            "PostgreSQL".to_string(),
            "Kubernetes".to_string(),
            "REST API".to_string(),
            "Akshat".to_string(),
            "Ollama".to_string(),
        ];
        for (heard, written) in [
            (
                "We should review PostgreSQL, Cuba Ernets, and the REST API before release.",
                "We should review PostgreSQL, Kubernetes, and the REST API before release.",
            ),
            (
                "Akshut will review the pull request.",
                "Akshat will review the pull request.",
            ),
            ("We bought new cabinets.", "We bought new cabinets."),
            ("We had Cuban food.", "We had Cuban food."),
            ("Cube nets are cheap.", "Cube nets are cheap."),
            ("Ukshut is here.", "Akshat is here."),
            ("Run it with Alama locally.", "Run it with Ollama locally."),
            ("Call me tomorrow.", "Call me tomorrow."),
            ("It was a long drama.", "It was a long drama."),
        ] {
            assert_eq!(apply_custom_words(heard, &words, 0.18), written, "{heard}");
        }
    }

    /// The lab's sound-alike controls: a common word the recognizer wrote stays,
    /// while misheard non-words and case-only fixes still become the term.
    #[test]
    fn everyday_words_with_a_small_word_are_no_term() {
        let words = ["REST API", "PyTorch", "InDesign"].map(String::from);
        for (text, expected) in [
            ("Send the rest of the files.", "Send the rest of the files."),
            (
                "Rest up, and the rest of it can wait.",
                "Rest up, and the rest of it can wait.",
            ),
            ("Call the rest API.", "Call the REST API."),
            (
                "Open in design and pie torch.",
                "Open InDesign and PyTorch.",
            ),
        ] {
            assert_eq!(apply_custom_words(text, &words, 0.18), expected);
        }
    }

    #[test]
    fn test_apply_custom_words_leaves_common_words_alone() {
        let words: Vec<String> = [
            "Qwen",
            "Wispr",
            "Nikhil",
            "Vercel",
            "Parakeet",
            "Kubernetes",
        ]
        .iter()
        .map(|w| w.to_string())
        .collect();
        for (heard, written) in [
            (
                "She said the queen was in town.",
                "She said the queen was in town.",
            ),
            (
                "A whisper flowed through the room.",
                "A whisper flowed through the room.",
            ),
            (
                "Nickel and copper are metals.",
                "Nickel and copper are metals.",
            ),
            ("Ship the preview on Versal.", "Ship the preview on Vercel."),
            ("Try the Quen model.", "Try the Qwen model."),
            ("Use parakeet for English.", "Use Parakeet for English."),
            (
                "We should review Cuba Ernets.",
                "We should review Kubernetes.",
            ),
        ] {
            assert_eq!(apply_custom_words(heard, &words, 0.18), written, "{heard}");
        }
    }

    #[test]
    fn test_apply_custom_words_preserves_prefix_before_exact_suffix() {
        let words = vec!["OpenAI".to_string()];
        assert_eq!(
            apply_custom_words("use an Open AI model", &words, 0.5),
            "use an OpenAI model"
        );
        assert_eq!(apply_custom_words("not Open AI", &words, 0.5), "not OpenAI");
    }

    #[test]
    fn test_apply_custom_words_ngram_preserves_case() {
        let text = "CHARGE B is great";
        let custom_words = vec!["ChargeBee".to_string()];
        let result = apply_custom_words(text, &custom_words, 0.5);
        assert!(result.contains("CHARGEBEE"));
    }

    #[test]
    fn test_apply_custom_words_ngram_with_spaces_in_custom() {
        // Custom word with space should also match against split words
        let text = "using Mac Book Pro";
        let custom_words = vec!["MacBook Pro".to_string()];
        let result = apply_custom_words(text, &custom_words, 0.5);
        assert_eq!(result, "using MacBook Pro");
    }

    #[test]
    fn test_apply_custom_words_trailing_number_not_doubled() {
        // Verify that trailing non-alpha chars (like numbers) aren't double-counted
        // between build_ngram stripping them and extract_punctuation capturing them
        let text = "use GPT4 for this";
        let custom_words = vec!["GPT-4".to_string()];
        let result = apply_custom_words(text, &custom_words, 0.5);
        // Should NOT produce "GPT-44" (double-counting the trailing 4)
        assert!(
            !result.contains("GPT-44"),
            "got double-counted result: {}",
            result
        );
    }

    #[test]
    fn test_apply_custom_words_matches_ampersand_word() {
        let text = "send it to RD for review";
        let custom_words = vec!["R&D".to_string()];
        let result = apply_custom_words(text, &custom_words, 0.18);
        assert_eq!(result, "send it to R&D for review");
    }

    #[test]
    fn test_apply_custom_words_matches_spoken_ampersand_word() {
        let text = "send it to R and D for review";
        let custom_words = vec!["R&D".to_string()];
        let result = apply_custom_words(text, &custom_words, 0.18);
        assert_eq!(result, "send it to R&D for review");
    }

    #[test]
    fn test_apply_custom_words_preserves_ampersand_word() {
        let text = "send it to R&D for review";
        let custom_words = vec!["R&D".to_string()];
        let result = apply_custom_words(text, &custom_words, 0.18);
        assert_eq!(result, "send it to R&D for review");
    }

    #[test]
    fn test_apply_custom_words_handles_unicode_punctuation() {
        let text = "「Handee。」";
        let custom_words = vec!["Handy".to_string()];
        let result = apply_custom_words(text, &custom_words, 0.5);
        assert_eq!(result, "「Handy。」");
    }

    #[test]
    fn test_apply_custom_words_skips_cjk_fuzzy_matching() {
        let text = "你好。";
        let custom_words = vec!["你号".to_string()];
        let result = apply_custom_words(text, &custom_words, 1.0);
        assert_eq!(result, text);
    }
}
