import { strict as assert } from "node:assert";
import {
  formatCountdown,
  formatDay,
  formatLength,
  formatWhen,
  roundLateness,
} from "./dateFormat";

const now = new Date(2026, 0, 2, 0, 30);
const day = (year: number, month: number, date: number, hour = 12) =>
  formatDay(new Date(year, month, date, hour).getTime(), "en-US", now);

assert.equal(day(2026, 0, 2, 0), "Today");
// By the calendar, not by hours.
assert.equal(day(2026, 0, 1, 23), "Yesterday");
assert.equal(day(2025, 11, 31), "Wednesday, December 31, 2025");
assert.equal(
  formatDay(new Date(2026, 0, 5).getTime(), "en-US", new Date(2026, 5, 1)),
  "Monday, January 5",
);

const when = (month: number, date: number) =>
  formatWhen(new Date(2026, month, date, 15).getTime(), "en-US", now).replace(
    "\u202f",
    " ",
  );
assert.equal(when(0, 2), "3:00 PM");
assert.equal(when(0, 3), "Tomorrow, 3:00 PM");
assert.equal(when(0, 5), "Mon, 3:00 PM");
// Not "Fri" for the Friday after this one.
assert.equal(when(0, 9), "Jan 9, 3:00 PM");

const minutes = (n: number) => n * 60_000;
assert.equal(formatCountdown(minutes(10) - 18_000), "9:42");
assert.equal(formatCountdown(minutes(84) + 8_000), "1:24:08");
// The last second counts until it is over.
assert.equal(formatCountdown(1), "0:01");
assert.equal(formatCountdown(-5), "0:00");
assert.equal(formatLength(minutes(1), "en"), "1 minute");
assert.equal(formatLength(minutes(90), "en"), "1 hour 30 minutes");
assert.equal(formatLength(45_000, "en"), "45 seconds");
assert.equal(formatLength(minutes(10), "en", "short"), "10 min");
assert.equal(roundLateness(125_000), minutes(2));
assert.equal(roundLateness(40_000), 40_000);

console.log("dateFormat: ok");
