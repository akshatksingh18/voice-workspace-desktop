import assert from "node:assert/strict";
import type { Block, MeetingSummary } from "@/bindings";
import {
  applyChange,
  defaultName,
  duration,
  emptyTranscript,
  fromBlocks,
  meetingDays,
  talkTime,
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

// Talk time adds up per speaker, the longest first.
assert.deepEqual(talkTime([]), []);
assert.deepEqual(
  talkTime([
    block(1, 0, "a"),
    block(2, 1000, "b"),
    block(4, 3000, "c"),
    { ...block(6, 5000, "d"), end_ms: 5000 },
  ]),
  [
    { speakerKey: "others", ms: 2000, percent: 67 },
    { speakerKey: "you", ms: 1000, percent: 33 },
  ],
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

// Diarization relabels an "Others" utterance: its block shrinks to the words
// before it, and the new speaker's block and the words after it arrive with
// fresh ids, which still show in time order.
const others = (id: number, start: number, end: number, key = "others") => ({
  ...block(id, start, "words"),
  source: "system" as const,
  speaker_key: key,
  end_ms: end,
});
let split = applyChange(emptyTranscript(), {
  kind: "upsert",
  block: others(2, 0, 6000),
  version: 1,
});
split = applyChange(split, {
  kind: "upsert",
  block: others(6, 4000, 6000),
  version: 4,
});
split = applyChange(split, {
  kind: "upsert",
  block: others(4, 2000, 4000, "speaker-1"),
  version: 3,
});
split = applyChange(split, {
  kind: "upsert",
  block: others(2, 0, 2000),
  version: 2,
});
assert.deepEqual(
  split.blocks.map((b) => [b.id, b.speaker_key, b.end_ms]),
  [
    [2, "others", 2000],
    [4, "speaker-1", 4000],
    [6, "others", 6000],
  ],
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

// The timeline: one group per local day; a meeting that ended unexpectedly has
// no length, and a day that comes back in a search stays apart.
const meeting = (id: number, start: Date, minutes: number | null) =>
  ({
    id,
    started_at: start.getTime(),
    ended_at: minutes === null ? null : start.getTime() + minutes * 60_000,
  }) as MeetingSummary;
assert.deepEqual(
  meetingDays([
    meeting(5, new Date(2026, 0, 5, 23, 50), 30),
    meeting(4, new Date(2026, 0, 5, 0, 5), 10),
    meeting(3, new Date(2026, 0, 4, 23, 59), null),
    meeting(2, new Date(2026, 0, 5, 9, 0), 5),
  ]).map((day) => [day.meetings.map((m) => m.id), day.ms / 60_000]),
  [
    [[5, 4], 40],
    [[3], 0],
    [[2], 5],
  ],
);
assert.deepEqual(meetingDays([]), []);

console.log("meeting transcript tests passed");
