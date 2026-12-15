import type { WordReplacement } from "@/bindings";
import { MAX_CUSTOM_WORD } from "../dictionary/customWords";

// A fix longer than this (on either side) is a rewrite, not a mishearing.
const MAX_WORDS = 4;
// Offer at most this many rules per edit.
const MAX_SUGGESTIONS = 3;

// Punctuation around a word, which a Word Replacement ignores anyway.
const EDGE_PUNCTUATION = /^[^\p{L}\p{N}]+|[^\p{L}\p{N}]+$/gu;

const bare = (word: string) => word.replace(EDGE_PUNCTUATION, "");

/** The words of a text, and whether each one opens a sentence. */
const tokens = (text: string) => {
  const words: string[] = [];
  const opens: boolean[] = [];
  let sentenceStart = true;
  for (const raw of text.split(/\s+/)) {
    const word = bare(raw);
    if (word.length > 0) {
      words.push(word);
      opens.push(sentenceStart);
      sentenceStart = false;
    }
    if (/[.!?]["')\u201d]*$/u.test(raw)) sentenceStart = true;
  }
  return { words, opens };
};

/** Pairs of word ranges that differ, from a longest-common-subsequence diff. */
const changedRuns = (before: string[], after: string[]) => {
  const rows = before.length;
  const cols = after.length;
  // common[i][j] = LCS length of before[i..] and after[j..].
  const common = Array.from({ length: rows + 1 }, () =>
    new Array<number>(cols + 1).fill(0),
  );
  for (let i = rows - 1; i >= 0; i--) {
    for (let j = cols - 1; j >= 0; j--) {
      common[i][j] =
        before[i] === after[j]
          ? common[i + 1][j + 1] + 1
          : Math.max(common[i + 1][j], common[i][j + 1]);
    }
  }
  const runs: { removed: string[]; added: string[]; addedAt: number }[] = [];
  let removed: string[] = [];
  let added: string[] = [];
  let addedAt = 0;
  const flush = () => {
    if (removed.length || added.length) runs.push({ removed, added, addedAt });
    removed = [];
    added = [];
  };
  let i = 0;
  let j = 0;
  while (i < rows || j < cols) {
    if (i < rows && j < cols && before[i] === after[j]) {
      flush();
      i++;
      j++;
    } else if (
      j >= cols ||
      (i < rows && common[i + 1][j] >= common[i][j + 1])
    ) {
      removed.push(before[i++]);
    } else {
      if (added.length === 0) addedAt = j;
      added.push(after[j++]);
    }
  }
  flush();
  return runs;
};

// "the" → "The" is only a sentence start, not a word to learn.
const onlyCapitalized = (from: string, to: string) =>
  from === from.toLowerCase() &&
  to === from.charAt(0).toUpperCase() + from.slice(1);

/**
 * Each run of up to four changed words that was replaced (not only added or
 * deleted, and not only a sentence start capitalized), with whether its new
 * words open a sentence.
 */
const fixes = (before: string, after: string) => {
  const edited = tokens(after);
  const found: (WordReplacement & { opensSentence: boolean })[] = [];
  for (const { removed, added, addedAt } of changedRuns(
    tokens(before).words,
    edited.words,
  )) {
    if (removed.length === 0 || added.length === 0) continue;
    if (removed.length > MAX_WORDS || added.length > MAX_WORDS) continue;
    const from = removed.join(" ");
    const to = added.join(" ");
    if (onlyCapitalized(from, to)) continue;
    found.push({ from, to, opensSentence: edited.opens[addedAt] });
  }
  return found;
};

/**
 * Word Replacements that would have turned `before` into `after`. Rules for a
 * phrase that already has one are left out.
 */
export function suggestReplacements(
  before: string,
  after: string,
  existing: WordReplacement[],
): WordReplacement[] {
  const known = new Set(existing.map((rule) => rule.from.toLowerCase()));
  const suggestions: WordReplacement[] = [];
  for (const { from, to } of fixes(before, after)) {
    const key = from.toLowerCase();
    if (known.has(key)) continue;
    known.add(key);
    suggestions.push({ from, to });
    if (suggestions.length === MAX_SUGGESTIONS) break;
  }
  return suggestions;
}

// First letters that sound alike, as the app's Custom Words matching treats
// them ("Cuba Ernets" → Kubernetes, "Ukshut" → Akshat).
const SAME_SOUND: Record<string, string> = {
  k: "c",
  q: "c",
  z: "s",
  j: "g",
  e: "a",
  i: "a",
  o: "a",
  u: "a",
};
const firstSound = (word: string) => {
  const letter = word.charAt(0).toLowerCase();
  return SAME_SOUND[letter] ?? letter;
};

/**
 * Names and terms a fix wrote over a mishearing ("readies" → "Redis",
 * "Akshit" → "Akshat"), offered as Custom Words, which also catch the
 * recognizer's other spellings of them. Like Wispr Flow's auto-learned words,
 * but only added on a click. The new words are one or two words, each with a
 * capital that is not just a sentence start, start with a letter that sounds like
 * the misheard one, and are not Custom Words yet.
 */
export function suggestCustomWords(
  before: string,
  after: string,
  customWords: string[],
): string[] {
  const known = new Set(customWords.map((word) => word.toLowerCase()));
  const suggestions: string[] = [];
  for (const { from, to, opensSentence } of fixes(before, after)) {
    const key = to.toLowerCase();
    if (known.has(key) || to === key) continue;
    if (to.length < 3 || to.length > MAX_CUSTOM_WORD) continue;
    const parts = to.split(" ");
    if (parts.length > 2) continue;
    // "tonight" → "to Tokyo": only a name counts, every word of it capitalized.
    if (parts.some((part) => part === part.toLowerCase())) continue;
    if (firstSound(from) !== firstSound(to)) continue;
    // "There plan" → "Their plan": the capital is only the sentence's.
    const rest = to.slice(1);
    if (opensSentence && rest === rest.toLowerCase() && !to.includes(" ")) {
      continue;
    }
    known.add(key);
    suggestions.push(to);
    if (suggestions.length === MAX_SUGGESTIONS) break;
  }
  return suggestions;
}
