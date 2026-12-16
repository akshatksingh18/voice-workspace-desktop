import assert from "node:assert/strict";
import type { Block } from "@/bindings";
import {
  applyChange,
  defaultName,
  duration,
  emptyTranscript,
  fromBlocks,
  timestamp,
  transcriptText,
} from "./meetingTranscript";

const block = (
  id: number,
  start: number,
  text: string,
  final = true,
): Block => ({
  id,
  source: id % 2 ? "mic" : "system",
  speaker_key: id % 2 ? "you" : "others",
  text,
  start_ms: start,
  end_ms: start + 1000,
  is_final: final,
});

// Blocks arrive out of time order and are shown in time order.
let t = emptyTranscript();
t = applyChange(t, {
  kind: "upsert",
  block: block(2, 5000, "later"),
  version: 1,
});
t = applyChange(t, {
  kind: "upsert",
  block: block(1, 1000, "first", false),
  version: 2,
});
assert.deepEqual(
  t.blocks.map((b) => b.id),
  [1, 2],
);

// A newer version replaces the text; a repeated or older one is ignored.
t = applyChange(t, {
  kind: "upsert",
  block: block(1, 1000, "first words"),
  version: 3,
});
const same = applyChange(t, {
  kind: "upsert",
  block: block(1, 1000, "first"),
  version: 2,
});
assert.equal(same, t);
assert.equal(t.blocks[0].text, "first words");
assert.equal(t.blocks.length, 2);

// A retract removes the block, and a late upsert cannot bring it back.
t = applyChange(t, { kind: "retract", id: 2, version: 4 });
t = applyChange(t, {
  kind: "upsert",
  block: block(2, 5000, "later"),
  version: 1,
});
assert.deepEqual(
  t.blocks.map((b) => b.id),
  [1],
);

// A saved meeting starts sorted, and its first change applies.
const saved = fromBlocks([block(3, 9000, "c"), block(1, 0, "a")]);
assert.deepEqual(
  saved.blocks.map((b) => b.id),
  [1, 3],
);
assert.equal(
  applyChange(saved, { kind: "retract", id: 3, version: 1 }).blocks.length,
  1,
);

// Names and times match the backend's transcript text.
assert.equal(defaultName("you"), "You");
assert.equal(defaultName("others"), "Others");
assert.equal(defaultName("speaker-2"), "Speaker 2");
assert.equal(defaultName("x"), "Unknown speaker");
assert.equal(timestamp(65_400), "[1:05]");
assert.equal(timestamp(3_725_000), "[1:02:05]");
assert.equal(duration(-5), "0:00");
assert.equal(
  transcriptText(
    [block(1, 0, "Hello."), block(2, 61_000, ""), block(4, 62_000, "Hi.")],
    { others: "Priya" },
  ),
  "You [0:00]: Hello.\n\nPriya [1:02]: Hi.",
);

console.log("meeting transcript tests passed");
