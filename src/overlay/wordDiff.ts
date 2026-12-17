/** The voice edit preview's inline change: the words of the selected text
 *  and of the edited text, marked kept, removed or added, in reading order. */

export type Piece = { kind: "same" | "removed" | "added"; text: string };

/** Words with the space after each, so joining the pieces gives the text. */
const split = (text: string): string[] => text.match(/\S+\s*|\s+/g) ?? [];

/** Compares on the word alone, so a word that only gained a space after it
 *  stays "same". */
const key = (token: string) => token.trimEnd();

/** Longest common subsequence over words; texts past `limit` words each are
 *  shown as one removal and one addition (the preview stays fast). */
export const wordDiff = (
  before: string,
  after: string,
  limit = 400,
): Piece[] => {
  const a = split(before);
  const b = split(after);
  if (a.length > limit || b.length > limit) {
    return merge([
      { kind: "removed", text: before },
      { kind: "added", text: after },
    ]);
  }
  // lengths[i][j]: common words of a[i..] and b[j..].
  const lengths = Array.from({ length: a.length + 1 }, () =>
    new Array<number>(b.length + 1).fill(0),
  );
  for (let i = a.length - 1; i >= 0; i--) {
    for (let j = b.length - 1; j >= 0; j--) {
      lengths[i][j] =
        key(a[i]) === key(b[j])
          ? lengths[i + 1][j + 1] + 1
          : Math.max(lengths[i + 1][j], lengths[i][j + 1]);
    }
  }
  const pieces: Piece[] = [];
  let i = 0;
  let j = 0;
  while (i < a.length && j < b.length) {
    if (key(a[i]) === key(b[j])) {
      pieces.push({ kind: "same", text: b[j] });
      i++;
      j++;
    } else if (lengths[i + 1][j] >= lengths[i][j + 1]) {
      pieces.push({ kind: "removed", text: a[i++] });
    } else {
      pieces.push({ kind: "added", text: b[j++] });
    }
  }
  while (i < a.length) pieces.push({ kind: "removed", text: a[i++] });
  while (j < b.length) pieces.push({ kind: "added", text: b[j++] });
  return merge(pieces);
};

/** Joins neighbours of one kind, and puts a removal before the addition
 *  that replaces it. */
const merge = (pieces: Piece[]): Piece[] => {
  const out: Piece[] = [];
  for (const piece of pieces) {
    if (!piece.text) continue;
    const last = out[out.length - 1];
    if (last && last.kind === piece.kind) {
      last.text += piece.text;
    } else if (last && last.kind === "added" && piece.kind === "removed") {
      out.splice(out.length - 1, 0, { ...piece });
    } else {
      out.push({ ...piece });
    }
  }
  // A removal moved in front may now sit next to another removal.
  return out.reduce<Piece[]>((joined, piece) => {
    const last = joined[joined.length - 1];
    if (last && last.kind === piece.kind) last.text += piece.text;
    else joined.push({ ...piece });
    return joined;
  }, []);
};

/** The edited text the pieces describe (everything but the removals). */
export const edited = (pieces: Piece[]): string =>
  pieces
    .filter((piece) => piece.kind !== "removed")
    .map((piece) => piece.text)
    .join("");
