/**
 * The live transcript as the Meetings page holds it: the blocks the backend
 * sends, applied in any order and any number of times, and the text Copy
 * puts on the clipboard (the same `Name [m:ss]: text` as the backend's).
 */
import type { Block, BlockChange, MeetingSummary } from "@/bindings";

export interface Transcript {
  /** Shown blocks, in time order. */
  blocks: Block[];
  /**
   * The newest change applied per block id, kept after a retract so a late
   * upsert cannot bring the block back.
   */
  versions: Record<number, number>;
}

export const emptyTranscript = (): Transcript => ({ blocks: [], versions: {} });

/** A saved meeting's blocks, as `get_meeting` returns them. */
export const fromBlocks = (blocks: Block[]): Transcript => ({
  blocks: [...blocks].sort(byTime),
  versions: {},
});

const byTime = (a: Block, b: Block) => a.start_ms - b.start_ms || a.id - b.id;

/** Applies one change; an older or repeated change leaves it as it was. */
export const applyChange = (
  transcript: Transcript,
  change: BlockChange,
): Transcript => {
  const id = change.kind === "upsert" ? change.block.id : change.id;
  const seen = transcript.versions[id];
  if (seen !== undefined && change.version <= seen) return transcript;
  const versions = { ...transcript.versions, [id]: change.version };
  const others = transcript.blocks.filter((block) => block.id !== id);
  if (change.kind === "retract") return { blocks: others, versions };
  return { blocks: [...others, change.block].sort(byTime), versions };
};

/** The name shown for a speaker the user has not named. */
export const defaultName = (speakerKey: string): string => {
  if (speakerKey === "you") return "You";
  if (speakerKey === "others") return "Others";
  const n = speakerKey.startsWith("speaker-") ? speakerKey.slice(8) : "";
  return n ? `Speaker ${n}` : "Unknown speaker";
};

const MAX_SPEAKERS = 99;
const speakerNumber = (key: string) =>
  key.startsWith("speaker-") ? Number(key.slice(8)) || 0 : 0;

/** Whom a block can be given to: everyone in the meeting, and one new voice. */
export const speakerChoices = (
  blocks: Block[],
  names: Partial<Record<string, string>>,
): { keys: string[]; added: string | null } => {
  const numbered = new Set(
    [...blocks.map((block) => block.speaker_key), ...Object.keys(names)].filter(
      (key) => speakerNumber(key) > 0,
    ),
  );
  const keys = [...numbered].sort(
    (a, b) => speakerNumber(a) - speakerNumber(b),
  );
  const next = speakerNumber(keys[keys.length - 1] ?? "") + 1;
  return {
    keys: ["you", "others", ...keys],
    added: next <= MAX_SPEAKERS ? `speaker-${next}` : null,
  };
};

/** `text` cut at each place `wanted` is found: every second piece is a match. */
export const splitAtMatches = (text: string, wanted: string): string[] =>
  wanted
    ? text.split(
        new RegExp(`(${wanted.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")})`, "gi"),
      )
    : [text];

export const hasMatch = (text: string, wanted: string) =>
  splitAtMatches(text, wanted).length > 1;

export const speakerName = (
  speakerKey: string,
  names: Partial<Record<string, string>>,
) => names[speakerKey] || defaultName(speakerKey);

/** "[m:ss]" from the meeting start, "[h:mm:ss]" from an hour on. */
export const timestamp = (ms: number) => {
  const seconds = Math.floor(ms / 1000);
  const h = Math.floor(seconds / 3600);
  const m = Math.floor(seconds / 60) % 60;
  const s = String(seconds % 60).padStart(2, "0");
  return h > 0 ? `[${h}:${String(m).padStart(2, "0")}:${s}]` : `[${m}:${s}]`;
};

/** "m:ss" or "h:mm:ss", for the running clock. */
export const duration = (ms: number) => timestamp(Math.max(0, ms)).slice(1, -1);

/**
 * Neighbours that started on the same local day, and how long they ran
 * together. A search may give a day twice, as it puts the closest match first.
 */
export const meetingDays = (meetings: MeetingSummary[]) => {
  const days: { date: string; ms: number; meetings: MeetingSummary[] }[] = [];
  for (const meeting of meetings) {
    const date = new Date(meeting.started_at).toDateString();
    const ms = Math.max(0, (meeting.ended_at ?? 0) - meeting.started_at);
    const last = days[days.length - 1];
    if (last?.date === date) {
      last.meetings.push(meeting);
      last.ms += ms;
    } else {
      days.push({ date, ms, meetings: [meeting] });
    }
  }
  return days;
};

export const blockText = (
  block: Block,
  names: Partial<Record<string, string>>,
) =>
  `${speakerName(block.speaker_key, names)} ${timestamp(block.start_ms)}: ${block.text}`;

/** How long each speaker talked, the longest first. */
export const talkTime = (blocks: Block[]) => {
  const times = new Map<string, number>();
  for (const { speaker_key, start_ms, end_ms } of blocks) {
    const ms = Math.max(0, end_ms - start_ms);
    times.set(speaker_key, (times.get(speaker_key) ?? 0) + ms);
  }
  const total = [...times.values()].reduce((sum, ms) => sum + ms, 0);
  return [...times]
    .filter(([, ms]) => ms > 0)
    .sort((a, b) => b[1] - a[1])
    .map(([speakerKey, ms]) => ({
      speakerKey,
      ms,
      percent: Math.round((ms / total) * 100),
    }));
};

/** Every block with text, separated by a blank line. */
export const transcriptText = (
  blocks: Block[],
  names: Partial<Record<string, string>>,
) =>
  blocks
    .filter((block) => block.text)
    .map((block) => blockText(block, names))
    .join("\n\n");

/** The first moment after `day`, a date field's "2027-01-05", in this place's
 * time; null while there is none. */
export const dayAfter = (day: string) => {
  const [year, month, date] = day.split("-").map(Number);
  // A year still being typed is not one to list from.
  if (!date || year < 1000) return null;
  return new Date(year, month - 1, date + 1).getTime();
};
