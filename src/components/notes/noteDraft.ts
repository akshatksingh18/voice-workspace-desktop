/** A note being edited: saves itself, and never overwrites a dictation. */
import type { Note, NoteSave } from "@/bindings";

export interface NoteFields {
  title: string;
  body: string;
  tags: string[];
}

/** The stored side of a draft. Every call rejects when it fails. */
export interface NoteBackend {
  create: (fields: NoteFields) => Promise<Note>;
  save: (
    id: number,
    baseRevision: number,
    fields: NoteFields,
  ) => Promise<NoteSave>;
}

type DraftStatus = "saved" | "saving" | "failed" | "conflict";

const AUTOSAVE_MS = 800;

const NO_TEXT: NoteFields = { title: "", body: "", tags: [] };

const fieldsOf = (note: Note): NoteFields => ({
  title: note.title,
  body: note.body,
  tags: note.tags,
});

const sameTags = (a: string[], b: string[]) => a.join("\n") === b.join("\n");

const sameFields = (a: NoteFields, b: NoteFields) =>
  a.title === b.title && a.body === b.body && sameTags(a.tags, b.tags);

const joinText = (first: string, second: string) =>
  first && second && !first.endsWith("\n")
    ? `${first}\n${second}`
    : first + second;

/**
 * Keeps both what was typed and what the note gained meanwhile. A dictation
 * only adds to the end; after any other change, both texts are kept whole.
 */
export const mergeNote = (
  base: NoteFields,
  typed: NoteFields,
  stored: NoteFields,
): NoteFields => {
  let body: string;
  if (typed.body === base.body || typed.body === stored.body) {
    body = stored.body;
  } else if (stored.body.startsWith(base.body)) {
    const added = stored.body.slice(base.body.length).replace(/^\n/, "");
    body = joinText(typed.body, added);
  } else {
    body = joinText(typed.body, stored.body);
  }
  return {
    title: typed.title === base.title ? stored.title : typed.title,
    body,
    tags: sameTags(typed.tags, base.tags) ? stored.tags : typed.tags,
  };
};

/** The tags with one added, or unchanged if it is blank or already there. */
export const addTag = (tags: string[], tag: string): string[] => {
  const clean = tag
    .trim()
    .replace(/^#+/, "")
    .split(/\s+/)
    .filter(Boolean)
    .join(" ");
  const known = tags.some((t) => t.toLowerCase() === clean.toLowerCase());
  return clean === "" || known ? tags : [...tags, clean];
};

export class NoteDraft {
  /** Null until a new note is first saved. */
  note: Note | null;
  fields: NoteFields;
  status: DraftStatus = "saved";
  /** Goes up with every change, for React to notice. */
  version = 0;

  /** What the stored note held when last read or written from here. */
  private base: NoteFields;
  /** A newer stored note that waits for "Keep both". */
  private newer: Note | null = null;
  private running: Promise<void> | null = null;
  private timer: ReturnType<typeof setTimeout> | undefined;
  private listeners = new Set<() => void>();

  constructor(
    note: Note | null,
    private backend: NoteBackend,
    private delay = AUTOSAVE_MS,
    /** What a new note holds from the start; it alone is not saved. */
    start: NoteFields = NO_TEXT,
    /** The meeting these notes were taken in. */
    readonly meetingId: number | null = null,
  ) {
    this.note = note;
    this.fields = note ? fieldsOf(note) : start;
    this.base = this.fields;
  }

  subscribe = (listener: () => void) => {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  };

  getVersion = () => this.version;

  get dirty() {
    return !sameFields(this.fields, this.base);
  }

  edit(change: Partial<NoteFields>) {
    this.fields = { ...this.fields, ...change };
    if (this.status !== "conflict") {
      if (this.dirty) this.status = "saving";
      else if (!this.running) this.status = "saved";
      this.schedule();
    }
    this.changed();
  }

  /** The title follows its meeting's, unless it was changed by itself. */
  retitle(from: string, to: string) {
    if (from === to || this.fields.title !== from) return;
    if (!this.note && !this.running) this.base = { ...this.base, title: to };
    this.edit({ title: to });
  }

  /** The stored note changed elsewhere: a dictation was added. */
  receive(note: Note) {
    const known = this.note;
    if (known?.id !== note.id || note.revision <= known.revision) return;
    // The stored note may hold text this draft doesn't know is saved yet;
    // saveOnce looks at it when the save is back.
    if (this.running) {
      this.newer = note;
      return;
    }
    this.take(note);
    this.changed();
  }

  /** Joins the typed text and the newer note, and saves the result. */
  async keepBoth() {
    this.merge();
    await this.run();
  }

  /** Saves whatever is unsaved, keeping both sides of a conflict. */
  async flush(): Promise<boolean> {
    // A dictation can land during any save, so a few rounds may be needed.
    for (let round = 0; round < 4; round++) {
      await this.running;
      if (this.status === "conflict") this.merge();
      if (!this.dirty && !this.running && this.status === "saved") return true;
      await this.run();
      if ((this.status as DraftStatus) === "failed") return false;
    }
    return !this.dirty;
  }

  /** Saves the note, creating it even if it is empty; null if that failed. */
  async store(): Promise<number | null> {
    if (!(await this.flush())) return null;
    if (!this.note) await this.run(true);
    return this.note?.id ?? null;
  }

  private changed() {
    this.version += 1;
    for (const listener of this.listeners) listener();
  }

  private schedule() {
    clearTimeout(this.timer);
    this.timer = setTimeout(() => void this.run(), this.delay);
  }

  /** Adopts a newer stored note, or sets it aside if there is unsaved text. */
  private take(note: Note) {
    if (this.dirty) {
      this.newer = note;
      this.status = "conflict";
      clearTimeout(this.timer);
      return;
    }
    this.note = note;
    this.fields = fieldsOf(note);
    this.base = this.fields;
    this.newer = null;
    this.status = "saved";
  }

  private merge() {
    const newer = this.newer;
    if (!newer) return;
    this.fields = mergeNote(this.base, this.fields, fieldsOf(newer));
    this.note = newer;
    this.base = fieldsOf(newer);
    this.newer = null;
    this.status = this.dirty ? "saving" : "saved";
    this.changed();
  }

  /** One save at a time; a save asked for during one follows it. */
  private async run(createEmpty = false): Promise<void> {
    clearTimeout(this.timer);
    while (this.running) await this.running;
    if (this.status === "conflict") return;
    if (this.dirty || (createEmpty && !this.note)) {
      this.running = this.saveOnce().finally(() => {
        this.running = null;
      });
      await this.running;
    } else {
      this.status = "saved";
    }
    this.changed();
  }

  private async saveOnce() {
    const sent = this.fields;
    this.status = "saving";
    this.changed();
    let stored: Note;
    try {
      if (!this.note) {
        stored = await this.backend.create(sent);
      } else {
        const { id, revision } = this.note;
        const result = await this.backend.save(id, revision, sent);
        if (result.outcome === "conflict") {
          this.take(result.current);
          return;
        }
        stored = result.note;
      }
    } catch (error) {
      // A dictation that landed meanwhile comes back as a conflict on retry.
      this.newer = null;
      this.status = "failed";
      console.error("Failed to save the note:", error);
      return;
    }
    this.note = stored;
    this.base = sent;
    this.status = "saved";
    const newer = this.newer;
    this.newer = null;
    if (newer && newer.revision > stored.revision) {
      this.take(newer);
    } else if (this.dirty) {
      this.status = "saving";
      this.schedule();
    }
  }
}
