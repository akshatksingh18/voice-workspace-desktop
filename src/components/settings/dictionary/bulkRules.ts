import type { WordReplacement } from "@/bindings";

// "heard -> written", "heard → written", "heard => written" or a tab.
const SEPARATOR = /\s*(?:->|→|=>|\t)\s*/;
const MAX_LENGTH = 80;

const tidy = (text: string) => text.replace(/\s+/g, " ").trim();

/**
 * Rules from pasted lines, one per line. Lines without a separator, over-long
 * phrases and phrases that already have a rule (or appear twice) are skipped.
 */
export function parseBulkRules(
  pasted: string,
  existing: WordReplacement[],
): { rules: WordReplacement[]; skipped: number } {
  const known = new Set(existing.map((rule) => rule.from.toLowerCase()));
  const rules: WordReplacement[] = [];
  let skipped = 0;
  for (const line of pasted.split(/\r?\n/)) {
    if (!line.trim()) continue;
    const parts = line.split(SEPARATOR);
    const from = tidy(parts[0] ?? "");
    const to = tidy(parts.slice(1).join(" "));
    if (
      parts.length < 2 ||
      !from ||
      from.length > MAX_LENGTH ||
      to.length > MAX_LENGTH ||
      known.has(from.toLowerCase())
    ) {
      skipped++;
      continue;
    }
    known.add(from.toLowerCase());
    rules.push({ from, to });
  }
  return { rules, skipped };
}
