// Time saved compares typing with speaking the same words (words per minute);
// the measured speaking speed replaces the assumed one once it is known.
export const TYPING_WPM = 40;
export const SPEAKING_WPM = 150;

/** Whole minutes saved by speaking `words` instead of typing them. */
export const minutesSaved = (words: number, speakingWpm = SPEAKING_WPM) =>
  Math.round(words / TYPING_WPM - words / Math.max(speakingWpm, TYPING_WPM));

/** The last `count` days, oldest first, today last. */
export const lastDays = (count: number, locale: string) => {
  const short = new Intl.DateTimeFormat(locale, { weekday: "short" });
  const today = new Date();
  return Array.from({ length: count }, (_, i) => {
    const day = new Date(today);
    day.setDate(today.getDate() - (count - 1 - i));
    return short.format(day);
  });
};

/** When the last seven days began, today being the last of them. */
export const weekStart = (now: Date) =>
  new Date(now.getFullYear(), now.getMonth(), now.getDate() - 6).getTime();
