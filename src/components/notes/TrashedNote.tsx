/** A note in the trash: read it, restore it, or delete it for good. */
import React, { useState } from "react";
import { ArrowLeft, Undo2 } from "lucide-react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { commands, type Note } from "@/bindings";
import { Button } from "../ui/Button";
import { Dialog } from "../ui/Dialog";
import { IconButton } from "./IconButton";
import { errorText, ok } from "./noteBackend";

export const TrashedNote: React.FC<{ note: Note; onClose: () => void }> = ({
  note,
  onClose,
}) => {
  const { t } = useTranslation();
  const [asking, setAsking] = useState(false);

  const restore = async () => {
    try {
      ok(await commands.restoreNote(note.id));
      toast.success(t("notes.restored"));
      onClose();
    } catch (error) {
      toast.error(t("notes.failed", { error: errorText(error) }));
    }
  };

  const deleteForever = async () => {
    setAsking(false);
    try {
      ok(await commands.deleteNoteForever(note.id));
      onClose();
    } catch (error) {
      toast.error(t("notes.failed", { error: errorText(error) }));
    }
  };

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-2">
      <div className="flex flex-wrap items-center gap-1.5">
        <IconButton label={t("notes.back")} onClick={onClose}>
          <ArrowLeft className="h-4 w-4" aria-hidden="true" />
        </IconButton>
        <span className="text-xs font-medium uppercase tracking-wide text-ink-3">
          {t("notes.inTrash")}
        </span>
        <span className="flex-1" />
        <Button
          variant="secondary"
          size="sm"
          className="flex items-center gap-2"
          onClick={restore}
        >
          <Undo2 className="h-4 w-4" aria-hidden="true" />
          <span>{t("notes.restore")}</span>
        </Button>
        <Button
          variant="danger-ghost"
          size="sm"
          onClick={() => setAsking(true)}
        >
          {t("notes.deleteForever")}
        </Button>
      </div>
      <h2 className="select-text px-1 text-lg font-semibold">
        {note.title || t("notes.untitled")}
      </h2>
      <div className="min-h-0 flex-1 cursor-text select-text overflow-y-auto whitespace-pre-wrap break-words rounded-lg border border-line px-3 py-2.5 text-sm leading-relaxed text-ink-2">
        {note.body}
      </div>
      <Dialog
        open={asking}
        title={t("notes.deleteTitle")}
        closeLabel={t("notes.cancel")}
        onOpenChange={setAsking}
        footer={
          <>
            <Button variant="secondary" onClick={() => setAsking(false)}>
              {t("notes.cancel")}
            </Button>
            <Button variant="danger" onClick={deleteForever}>
              {t("notes.deleteForever")}
            </Button>
          </>
        }
      >
        <p className="text-sm text-ink-2">{t("notes.deleteBody")}</p>
      </Dialog>
    </div>
  );
};
