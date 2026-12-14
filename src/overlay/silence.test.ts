import { strict as assert } from "node:assert";
import { hasSound } from "./silence";

assert.equal(hasSound(Array(16).fill(0)), false);
assert.equal(hasSound([]), false);
assert.equal(hasSound([0, 0, 0.0005]), false);
// Quiet room noise maps well above the floor.
assert.equal(hasSound([0, 0.2, 0]), true);

console.log("silence: ok");
