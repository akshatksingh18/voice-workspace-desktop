import { strict as assert } from "node:assert";
import { formatDay } from "./dateFormat";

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

console.log("dateFormat: ok");
