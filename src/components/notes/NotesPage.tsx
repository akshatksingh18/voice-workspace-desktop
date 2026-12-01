/** Notes: the list, or the one note that is open. */
import React, { useCallback, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { commands, type Note, type NoteFilter } from "@/bindings";
import { errorText, ok, openDraft, takeUnsavedDraft } from "./noteBackend";
import type { NoteDraft } from "./noteDraft";
import { NoteEditor } from "./NoteEditor";
import { NoteList } from "./NoteList";
import { TrashedNote } from "./TrashedNote";

type View =
  | { name: "list" }
  | { name: "note"; draft: NoteDraft }
  | { name: "trashed"; note: Note };

const ALL_NOTES: NoteFilter = { search: null, tag: null, trash: false };

export const NotesPage: React.FC = () => {
  const { t } = useTranslation();
  const [filter, setFilter] = useState(ALL_NOTES);
  const [view, setView] = useState<View>(() => {
    const draft = takeUnsavedDraft();
    return draft ? { name: "note", draft } : { name: "list" };
  });
  const showList = useCallback(() => setView({ name: "list" }), []);

  const openNote = async (id: number) => {
    try {
      const note = ok(await commands.getNote(id));
      setView(
        note.deleted_at === null
          ? { name: "note", draft: openDraft(note) }
          : { name: "trashed", note },
      );
    } catch (error) {
      toast.error(t("notes.failed", { error: errorText(error) }));
    }
  };

  return (
    <div className="max-w-3xl w-full mx-auto flex-1 min-h-0 flex flex-col">
      {view.name === "list" && (
        <NoteList
          filter={filter}
          onFilter={setFilter}
          onOpen={openNote}
          onNew={() => setView({ name: "note", draft: openDraft(null) })}
        />
      )}
      {view.name === "note" && (
        <NoteEditor draft={view.draft} onClose={showList} />
      )}
      {view.name === "trashed" && (
        <TrashedNote note={view.note} onClose={showList} />
      )}
    </div>
  );
};
