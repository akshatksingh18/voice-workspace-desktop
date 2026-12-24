/** Notes: the list, or the one note that is open. */
import React, { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { commands, type Note, type NoteFilter } from "@/bindings";
import { targetTaken, useOpenTarget } from "@/stores/openTargetStore";
import { errorText, ok, openDraft, unsavedDraft } from "./noteBackend";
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
    const draft = unsavedDraft();
    return draft ? { name: "note", draft } : { name: "list" };
  });
  const showList = useCallback(() => setView({ name: "list" }), []);

  const openNote = async (id: number) => {
    // Already open, maybe with words that are not saved yet.
    if (view.name === "note" && view.draft.note?.id === id) return;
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

  // One opened from the search over everything.
  const target = useOpenTarget((state) => state.target);
  useEffect(() => {
    if (target?.page !== "notes") return;
    targetTaken();
    void openNote(target.id);
  });

  return (
    <div className="max-w-4xl w-full mx-auto flex-1 min-h-0 flex flex-col">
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
