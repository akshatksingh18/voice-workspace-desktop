import assert from "node:assert/strict";
import { excerpt } from "./excerpt";

// A match near the start, or none, keeps the whole text on one line.
assert.equal(
  excerpt("  Hello there,\n\nthe budget is due ", "budget"),
  "Hello there, the budget is due",
);
assert.equal(excerpt("Hello there", ""), "Hello there");
assert.equal(excerpt("Hello there", "missing"), "Hello there");

// A later one starts a few whole words before it.
assert.equal(
  excerpt(`${"word ".repeat(20)}and then the Budget is due`, "budget"),
  "…word word and then the Budget is due",
);
assert.equal(excerpt(`${"x".repeat(60)}budget`, "budget"), "…budget");

console.log("excerpt: all assertions passed");
