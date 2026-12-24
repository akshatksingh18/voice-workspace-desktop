// How much is kept before the match, so it stays on a line that is cut off.
const BEFORE = 24;

/** `text` on one line, starting a few words before the first place that has
 * `search`, or all of it when the match is near the start. */
export const excerpt = (text: string, search: string) => {
  const line = text.replace(/\s+/g, " ").trim();
  const at = search ? line.toLowerCase().indexOf(search.toLowerCase()) : -1;
  if (at <= BEFORE) return line;
  const word = line.indexOf(" ", at - BEFORE);
  return `…${line.slice(word === -1 || word >= at ? at : word + 1)}`;
};
