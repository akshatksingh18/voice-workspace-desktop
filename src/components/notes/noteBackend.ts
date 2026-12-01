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

export const openDraft = (note: Note | null) => new NoteDraft(note, backend);

/** Saves a draft whose page closed. */
export const closeDraft = async (draft: NoteDraft) => {
  unsaved = draft;
  const saved = await draft.flush();
  if (saved && unsaved === draft) unsaved = null;
};

export const takeUnsavedDraft = (): NoteDraft | null => {
  const draft = unsaved;
  unsaved = null;
  return draft;
};
