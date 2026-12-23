import { strict as assert } from "node:assert";
import type { Note, NoteSave } from "@/bindings";
import { addTag, mergeNote, NoteDraft, type NoteFields } from "./noteDraft";

const makeNote = (body: string, revision = 1): Note => ({
  id: 7,
  title: "Plan",
  body,
  tags: ["work"],
  meeting_id: null,
  created_at: 0,
  updated_at: 0,
  revision,
  deleted_at: null,
});

/** The store's rules: a save on an old revision changes nothing. */
class FakeStore {
  note: Note | null;
  failing = false;
  created = false;
  saves = 0;
  /** Runs inside the next save, before or after it is written. */
  before: (() => void) | null = null;
  after: (() => void) | null = null;

  constructor(note: Note | null) {
    this.note = note;
  }

  create = async (fields: NoteFields): Promise<Note> => {
    if (this.failing) throw new Error("no disk");
    this.created = true;
    this.note = { ...makeNote(""), ...fields, revision: 1 };
    return this.note;
  };

  save = async (
    _id: number,
    baseRevision: number,
    fields: NoteFields,
  ): Promise<NoteSave> => {
    await Promise.resolve();
    if (this.failing) throw new Error("no disk");
    this.saves += 1;
    this.before?.();
    this.before = null;
    const current = this.note!;
    if (current.revision !== baseRevision) {
      return { outcome: "conflict", current };
    }
    const note = {
      ...current,
      ...fields,
      title: fields.title.trim(),
      revision: current.revision + 1,
    };
    this.note = note;
    this.after?.();
    this.after = null;
    return { outcome: "saved", note };
  };

  dictate(text: string): Note {
    const note = this.note!;
    const gap = note.body && !note.body.endsWith("\n") ? "\n" : "";
    this.note = {
      ...note,
      body: note.body + gap + text,
      revision: note.revision + 1,
    };
    return this.note;
  }
}

const open = (body: string) => {
  const store = new FakeStore(makeNote(body));
  // Long enough that only flush() saves.
  return { store, draft: new NoteDraft(store.note, store, 60_000) };
};

let checks = 0;
const test = async (_name: string, run: () => Promise<void> | void) => {
  await run();
  checks += 1;
};

await test("typed text is saved, once", async () => {
  const { store, draft } = open("a");
  draft.edit({ body: "ab" });
  assert.equal(draft.status, "saving");
  assert.equal(await draft.flush(), true);
  assert.equal(await draft.flush(), true);
  assert.equal(store.note!.body, "ab");
  assert.equal(store.saves, 1);
  assert.equal(draft.status, "saved");
});

await test("autosave runs by itself", async () => {
  const store = new FakeStore(makeNote("a"));
  const draft = new NoteDraft(store.note, store, 1);
  draft.edit({ body: "ab" });
  await new Promise((done) => setTimeout(done, 30));
  assert.equal(store.note!.body, "ab");
  assert.equal(draft.status, "saved");
});

await test("a trimmed title is not saved again", async () => {
  const { store, draft } = open("a");
  draft.edit({ title: "Plan B " });
  await draft.flush();
  await draft.flush();
  assert.equal(store.saves, 1);
  assert.equal(draft.fields.title, "Plan B ");
});

await test("a new note is created by its first text, then saved", async () => {
  const store = new FakeStore(null);
  const draft = new NoteDraft(null, store, 60_000);
  assert.equal(await draft.flush(), true);
  assert.equal(store.created, false);
  draft.edit({ body: "first" });
  await draft.flush();
  draft.edit({ body: "first, more" });
  await draft.flush();
  assert.equal(store.note!.body, "first, more");
  assert.equal(draft.note!.revision, 2);
});

await test("a new note's given title alone is not saved", async () => {
  const start = { title: "Standup", body: "", tags: [] };
  const store = new FakeStore(null);
  const draft = new NoteDraft(null, store, 60_000, start, 3);
  draft.retitle("Standup", "Monday standup");
  await draft.flush();
  assert.equal(store.created, false);
  draft.edit({ body: "typed" });
  await draft.flush();
  assert.equal(store.note!.title, "Monday standup");
  // It follows its meeting, until it has a title of its own.
  draft.retitle("Monday standup", "Weekly");
  await draft.flush();
  assert.equal(store.note!.title, "Weekly");
  draft.edit({ title: "Mine" });
  draft.retitle("Weekly", "Other");
  await draft.flush();
  assert.equal(store.note!.title, "Mine");
});

await test("an empty new note can be stored to dictate into", async () => {
  const store = new FakeStore(null);
  const draft = new NoteDraft(null, store, 60_000);
  assert.equal(await draft.store(), 7);
  draft.receive(store.dictate("spoken"));
  assert.equal(draft.fields.body, "spoken");
});

await test("a dictation shows at once when nothing is unsaved", () => {
  const { store, draft } = open("a");
  draft.receive(store.dictate("spoken"));
  assert.equal(draft.fields.body, "a\nspoken");
  assert.equal(draft.status, "saved");
});

await test("a dictation over unsaved text waits, and both are kept", async () => {
  const { store, draft } = open("a");
  draft.edit({ body: "a typed" });
  draft.receive(store.dictate("spoken"));
  assert.equal(draft.status, "conflict");
  assert.equal(draft.fields.body, "a typed");
  draft.edit({ body: "a typed more" });
  assert.equal(draft.status, "conflict");
  await draft.keepBoth();
  assert.equal(store.note!.body, "a typed more\nspoken");
  assert.equal(draft.fields.body, "a typed more\nspoken");
  assert.equal(draft.status, "saved");
});

await test("a dictation stored just before a save is kept", async () => {
  const { store, draft } = open("a");
  draft.edit({ body: "a typed" });
  store.before = () => draft.receive(store.dictate("spoken"));
  assert.equal(await draft.flush(), true);
  assert.equal(store.note!.body, "a typed\nspoken");
  assert.equal(draft.fields.body, "a typed\nspoken");
});

await test("a dictation stored just after a save is kept", async () => {
  const { store, draft } = open("a");
  draft.edit({ body: "a typed" });
  store.after = () => draft.receive(store.dictate("spoken"));
  assert.equal(await draft.flush(), true);
  assert.equal(draft.fields.body, "a typed\nspoken");
  assert.equal(draft.note!.revision, 3);
});

await test("typing and a dictation during a save both stay", async () => {
  const { store, draft } = open("a");
  draft.edit({ body: "a typed" });
  store.after = () => {
    draft.edit({ body: "a typed again" });
    draft.receive(store.dictate("spoken"));
  };
  assert.equal(await draft.flush(), true);
  assert.equal(store.note!.body, "a typed again\nspoken");
});

await test("two dictations while one waits are both kept", async () => {
  const { store, draft } = open("");
  draft.edit({ body: "typed" });
  draft.receive(store.dictate("one"));
  draft.receive(store.dictate("two"));
  await draft.keepBoth();
  assert.equal(store.note!.body, "typed\none\ntwo");
});

const logError = console.error;
console.error = () => {};
await test("a failed save keeps the text and can be tried again", async () => {
  const { store, draft } = open("a");
  store.failing = true;
  draft.edit({ body: "ab" });
  assert.equal(await draft.flush(), false);
  assert.equal(draft.status, "failed");
  assert.equal(draft.fields.body, "ab");
  store.dictate("spoken");
  store.failing = false;
  assert.equal(await draft.flush(), true);
  assert.equal(store.note!.body, "ab\nspoken");
});

console.error = logError;

await test("another note's dictation, or an old one, changes nothing", () => {
  const { draft } = open("a");
  draft.receive({ ...makeNote("other", 9), id: 8 });
  draft.receive(makeNote("old", 1));
  assert.equal(draft.fields.body, "a");
});

await test("merging", () => {
  const f = (title: string, body: string, tags: string[]) => ({
    title,
    body,
    tags,
  });
  const base = f("T", "a\n", []);
  assert.deepEqual(
    mergeNote(base, f("T2", "a\nb", ["x"]), f("T", "a\nspoken", ["y"])),
    f("T2", "a\nb\nspoken", ["x"]),
  );
  assert.deepEqual(
    mergeNote(base, f("T", "a\n", []), f("T3", "new", ["y"])),
    f("T3", "new", ["y"]),
  );
  assert.equal(
    mergeNote(base, f("T", "mine", []), f("T", "theirs", [])).body,
    "mine\ntheirs",
  );
});

await test("tags", () => {
  assert.deepEqual(addTag(["work"], " #idea  list "), ["work", "idea list"]);
  assert.deepEqual(addTag(["work"], "WORK"), ["work"]);
  assert.deepEqual(addTag(["work"], " # "), ["work"]);
});

console.log(`Note draft checks passed (${checks}).`);
