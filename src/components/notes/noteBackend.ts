/** The notes commands with their errors thrown, and the draft left unsaved. */
import { commands, type Note, type Result } from "@/bindings";
import { NoteDraft, type NoteBackend } from "./noteDraft";

export const ok = <T>(result: Result<T, string>): T => {
  if (result.status === "error") throw new Error(result.error);
  return result.data;
};

export const errorText = (error: unknown) =>
  error instanceof Error ? error.message : String(error);

const backend: NoteBackend = {
  create: async ({ title, body, tags }) =>
    ok(await commands.createNote(title, body, tags)),
  save: async (id, baseRevision, { title, body, tags }) =>
    ok(await commands.saveNote(id, baseRevision, title, body, tags)),
};

/**
 * The draft whose note could not be saved when its page closed; the page opens
 * it again, so its text is not lost.
 */
let unsaved: NoteDraft | null = null;
/** Settles when the drafts of closed pages are saved. */
let closing: Promise<unknown> = Promise.resolve();

export const openDraft = (note: Note | null) => new NoteDraft(note, backend);

/** Saves a draft whose page closed. */
export const closeDraft = (draft: NoteDraft) => {
  const save = async () => {
    unsaved = draft;
    const saved = await draft.flush();
    if (saved && unsaved === draft) unsaved = null;
  };
  closing = Promise.all([closing, save()]);
};

/** The user's own notes in a meeting; the note is made with its first text. */
export const openMeetingDraft = async (meetingId: number, title: string) => {
  // The page of the running meeting may still be saving them.
  await closing;
  if (unsaved?.meetingId === meetingId) return unsaved;
  const note = ok(await commands.getMeetingNote(meetingId));
  return new NoteDraft(
    note,
    {
      ...backend,
      create: async (fields) =>
        ok(
          await commands.createMeetingNote(
            meetingId,
            fields.title,
            fields.body,
            fields.tags,
          ),
        ),
    },
    undefined,
    { title, body: "", tags: [] },
    meetingId,
  );
};

/** Read while rendering, which React may repeat, so it changes nothing. */
export const unsavedDraft = () => unsaved;
