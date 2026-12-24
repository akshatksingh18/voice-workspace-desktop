import assert from "node:assert/strict";
import { putBack } from "./putBack";

const key = (word: string) => word.toLowerCase();

assert.deepEqual(putBack(["a", "c"], "b", 1, key), ["a", "b", "c"]);
assert.deepEqual(putBack(["b", "c"], "a", 0, key), ["a", "b", "c"]);
// The list got shorter meanwhile: it goes to the end.
assert.deepEqual(putBack(["a"], "d", 3, key), ["a", "d"]);
// Added again meanwhile, maybe written differently.
assert.equal(putBack(["a", "B"], "b", 0, key), null);

console.log("putBack tests passed");
