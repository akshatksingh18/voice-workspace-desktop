/**
 * The level meter's floor sits below ordinary room noise, so a working
 * microphone never sends all-zero levels for long; a muted or dead one does.
 */
export const SILENCE_WARN_MS = 3000;
const SILENT_LEVEL = 0.001;

/** Whether a frame of meter levels carries any sound at all. */
export const hasSound = (levels: number[]) =>
  levels.some((level) => level > SILENT_LEVEL);
