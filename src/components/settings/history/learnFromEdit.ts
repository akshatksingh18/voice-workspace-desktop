import type { WordReplacement } from "@/bindings";

// A fix longer than this (on either side) is a rewrite, not a mishearing.
const MAX_WORDS = 4;
// Offer at most this many rules per edit.
const MAX_SUGGESTIONS = 3;

// Punctuation around a word, which a Word Replacement ignores anyway.
const EDGE_PUNCTUATION = /^[^\p{L}\p{N}]+|[^\p{L}\p{N}]+$/gu;

const bare = (word: string) => word.replace(EDGE_PUNCTUATION, "");

const words = (text: string) =>
  text
    .split(/\s+/)
    .map(bare)
    .filter((word) => word.length > 0);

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
  const runs: { removed: string[]; added: string[] }[] = [];
  let removed: string[] = [];
  let added: string[] = [];
  const flush = () => {
    if (removed.length || added.length) runs.push({ removed, added });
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
 * Word Replacements that would have turned `before` into `after`: each run of
 * up to four changed words that was replaced (not only added or deleted).
 * Rules for a phrase that already has one are left out.
 */
export function suggestReplacements(
  before: string,
  after: string,
  existing: WordReplacement[],
): WordReplacement[] {
  const known = new Set(existing.map((rule) => rule.from.toLowerCase()));
  const suggestions: WordReplacement[] = [];
  for (const { removed, added } of changedRuns(words(before), words(after))) {
    if (removed.length === 0 || added.length === 0) continue;
    if (removed.length > MAX_WORDS || added.length > MAX_WORDS) continue;
    const from = removed.join(" ");
    const to = added.join(" ");
    if (onlyCapitalized(from, to)) continue;
    const key = from.toLowerCase();
    if (known.has(key)) continue;
    known.add(key);
    suggestions.push({ from, to });
    if (suggestions.length === MAX_SUGGESTIONS) break;
  }
  return suggestions;
}
