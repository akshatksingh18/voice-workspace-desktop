/**
 * Format a date string or timestamp to a localized date and time string
 * @param timestamp - Unix timestamp in seconds (as string)
 * @param locale - BCP 47 language tag (e.g., 'en', 'es', 'fr')
 * @returns Formatted date string
 */
export const formatDateTime = (timestamp: string, locale: string): string => {
  try {
    // Convert Unix timestamp (seconds) to milliseconds
    const timestampMs = parseInt(timestamp, 10) * 1000;
    const date = new Date(timestampMs);

    // Check if date is valid
    if (isNaN(date.getTime())) {
      return timestamp; // Return original if invalid
    }

    return new Intl.DateTimeFormat(locale, {
      year: "numeric",
      month: "long",
      day: "numeric",
      hour: "2-digit",
      minute: "2-digit",
    }).format(date);
  } catch (error) {
    console.error("Failed to format date:", error);
    return timestamp; // Fallback to original timestamp
  }
};

/** The time of day alone, for a list already grouped by day. */
export const formatTime = (timestampMs: number, locale: string): string =>
  new Intl.DateTimeFormat(locale, {
    hour: "2-digit",
    minute: "2-digit",
  }).format(timestampMs);

/** When something rings: "3:00 PM", "Tomorrow, 3:00 PM", "Mon, 3:00 PM". */
export const formatWhen = (
  timestampMs: number,
  locale: string,
  now = new Date(),
): string => {
  const date = new Date(timestampMs);
  const time = new Intl.DateTimeFormat(locale, { timeStyle: "short" }).format(
    date,
  );
  const days = daysBetween(now, date);
  if (days === 0) return time;
  const day =
    days === 1
      ? dayName(1, locale)
      : new Intl.DateTimeFormat(
          locale,
          days > 1 && days < 7
            ? { weekday: "short" }
            : { month: "short", day: "numeric" },
        ).format(date);
  return `${day}, ${time}`;
};

/** "7:35 AM, Friday, December 25" */
export const formatNow = (locale: string, now = new Date()): string => {
  const time = new Intl.DateTimeFormat(locale, { timeStyle: "short" });
  const day = new Intl.DateTimeFormat(locale, {
    weekday: "long",
    month: "long",
    day: "numeric",
  });
  return `${time.format(now)}, ${day.format(now)}`;
};

/** "Aug 3, 2026" */
export const formatShortDate = (timestampMs: number, locale: string): string =>
  new Intl.DateTimeFormat(locale, { dateStyle: "medium" }).format(timestampMs);

/** What is left of a timer: "9:42" or "1:24:08". */
export const formatCountdown = (ms: number): string => {
  const seconds = Math.max(0, Math.ceil(ms / 1000));
  const two = (n: number) => String(n).padStart(2, "0");
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor(seconds / 60) % 60;
  return hours > 0
    ? `${hours}:${two(minutes)}:${two(seconds % 60)}`
    : `${minutes}:${two(seconds % 60)}`;
};

/** A length in words: "10 minutes", "1 hour 30 minutes". */
export const formatLength = (
  ms: number,
  locale: string,
  unitDisplay: "long" | "short" = "long",
): string => {
  const seconds = Math.max(1, Math.round(ms / 1000));
  const parts: [number, string][] = [
    [Math.floor(seconds / 3600), "hour"],
    [Math.floor(seconds / 60) % 60, "minute"],
    [seconds % 60, "second"],
  ];
  return parts
    .filter(([count]) => count > 0)
    .map(([count, unit]) =>
      new Intl.NumberFormat(locale, {
        style: "unit",
        unit,
        unitDisplay,
      }).format(count),
    )
    .join(" ");
};

/** How late a timer rings: whole minutes, once there is one. */
export const roundLateness = (ms: number): number =>
  ms < 60_000 ? ms : Math.round(ms / 60_000) * 60_000;

/** By the calendar, not by hours. */
const daysBetween = (from: Date, to: Date): number => {
  const midnight = (day: Date) =>
    Date.UTC(day.getFullYear(), day.getMonth(), day.getDate());
  return (midnight(to) - midnight(from)) / 86_400_000;
};

/** "Yesterday", "Today" or "Tomorrow" */
const dayName = (days: number, locale: string): string => {
  const name = new Intl.RelativeTimeFormat(locale, {
    numeric: "auto",
  }).format(days, "day");
  return name.charAt(0).toLocaleUpperCase(locale) + name.slice(1);
};

/** A day's heading: "Today", "Yesterday", or the date with its weekday. */
export const formatDay = (
  timestampMs: number,
  locale: string,
  now = new Date(),
): string => {
  const date = new Date(timestampMs);
  const days = daysBetween(now, date);
  if (days === 0 || days === -1) return dayName(days, locale);
  return new Intl.DateTimeFormat(locale, {
    weekday: "long",
    month: "long",
    day: "numeric",
    year: date.getFullYear() === now.getFullYear() ? undefined : "numeric",
  }).format(date);
};
