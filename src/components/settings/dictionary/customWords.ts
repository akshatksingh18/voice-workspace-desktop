import type { SuggestedWord } from "@/bindings";

/** Custom Words cleaned as the box cleans what is typed, at most this long. */
export const MAX_CUSTOM_WORD = 50;

export const normalizeCustomWord = (word: string) =>
  word
    .replace(/[<>"']/g, "")
    .replace(/\s+/g, " ")
    .trim();

/**
 * Splits what was typed at commas, semicolons or line breaks and keeps the
 * words that are new: case is ignored when comparing, so "redis" is a repeat
 * of "Redis". Too-long words are skipped too.
 */
export const parseCustomWords = (
  input: string,
  existing: string[],
): { words: string[]; skipped: string[] } => {
  const seen = new Set(existing.map((word) => word.toLowerCase()));
  const words: string[] = [];
  const skipped: string[] = [];
  for (const part of input.split(/[,;\n]/)) {
    const word = normalizeCustomWord(part);
    if (!word) continue;
    if (word.length > MAX_CUSTOM_WORD || seen.has(word.toLowerCase())) {
      skipped.push(word);
      continue;
    }
    seen.add(word.toLowerCase());
    words.push(word);
  }
  return { words, skipped };
};

/** Suggested names that are not Custom Words yet (they can be typed in too). */
export const waitingWords = (
  suggested: SuggestedWord[] = [],
  customWords: string[] = [],
): SuggestedWord[] => {
  const known = new Set(customWords.map((word) => word.toLowerCase()));
  return suggested.filter(({ word }) => !known.has(word.toLowerCase()));
};
