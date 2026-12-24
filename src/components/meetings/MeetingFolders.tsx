/** The folders above the past meetings, and the heading of an open one. */
import React, { useState } from "react";
import { ArrowLeft, Folder, FolderPlus, Pencil, Trash2 } from "lucide-react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { commands, type MeetingFolder } from "@/bindings";
import { Button } from "../ui/Button";
import { Dialog } from "../ui/Dialog";
import { IconButton } from "../notes/IconButton";
import { errorText, ok } from "../notes/noteBackend";
import { FolderNameField } from "./FolderMenu";

export const FolderTiles: React.FC<{
  folders: MeetingFolder[];
  onOpen: (id: number) => void;
  onChanged: () => void;
}> = ({ folders, onOpen, onChanged }) => {
  const { t } = useTranslation();
  const [adding, setAdding] = useState(false);

  const create = async (name: string) => {
    setAdding(false);
    try {
      ok(await commands.createMeetingFolder(name));
      onChanged();
    } catch (error) {
      toast.error(t("meetings.failed", { error: errorText(error) }));
    }
  };

  return (
    <div className="grid grid-cols-[repeat(auto-fill,minmax(150px,1fr))] gap-2">
      {folders.map((folder) => (
        <button
          key={folder.id}
          type="button"
          onClick={() => onOpen(folder.id)}
          className="sheet flex min-w-0 cursor-pointer items-center gap-2.5 px-3 py-2 text-start transition-colors hover:bg-wash focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary"
        >
          <Folder className="h-4 w-4 shrink-0 text-ink-3" aria-hidden="true" />
          <span className="min-w-0">
            <span className="block truncate text-sm font-medium">
              {folder.name}
            </span>
            <span className="block text-xs text-ink-3">
              {t("meetings.folders.count", { count: folder.meetings })}
            </span>
          </span>
        </button>
      ))}
      {adding ? (
        <FolderNameField
          label={t("meetings.folders.name")}
          onSave={create}
          onCancel={() => setAdding(false)}
          className="min-h-[50px]"
        />
      ) : (
        <button
          type="button"
          onClick={() => setAdding(true)}
          className="flex min-h-[50px] cursor-pointer items-center gap-2.5 rounded-xl border border-dashed border-line-strong px-3 py-2 text-sm text-ink-2 transition-colors hover:bg-wash focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary"
        >
          <FolderPlus className="h-4 w-4 text-ink-3" aria-hidden="true" />
          {t("meetings.folders.new")}
        </button>
      )}
    </div>
  );
};

export const FolderHeading: React.FC<{
  folder: MeetingFolder;
  onClose: () => void;
  onChanged: () => void;
}> = ({ folder, onClose, onChanged }) => {
  const { t } = useTranslation();
  const [renaming, setRenaming] = useState(false);
  const [asking, setAsking] = useState(false);

  const rename = async (name: string) => {
    setRenaming(false);
    try {
      ok(await commands.renameMeetingFolder(folder.id, name));
      onChanged();
    } catch (error) {
      toast.error(t("meetings.failed", { error: errorText(error) }));
    }
  };

  const remove = async () => {
    setAsking(false);
    try {
      ok(await commands.deleteMeetingFolder(folder.id));
      onClose();
      onChanged();
    } catch (error) {
      toast.error(t("meetings.failed", { error: errorText(error) }));
    }
  };

  return (
    <div className="flex min-w-0 items-center gap-1">
      <IconButton label={t("meetings.folders.back")} onClick={onClose}>
        <ArrowLeft className="h-4 w-4" aria-hidden="true" />
      </IconButton>
      {renaming ? (
        <FolderNameField
          label={t("meetings.folders.name")}
          initial={folder.name}
          onSave={rename}
          onCancel={() => setRenaming(false)}
        />
      ) : (
        <h3 className="min-w-0 truncate font-display text-[18px] font-semibold leading-snug">
          {folder.name}
        </h3>
      )}
      <IconButton
        label={t("meetings.folders.rename")}
        onClick={() => setRenaming(true)}
      >
        <Pencil className="h-3.5 w-3.5" aria-hidden="true" />
      </IconButton>
      <IconButton
        label={t("meetings.folders.delete")}
        onClick={() => setAsking(true)}
      >
        <Trash2 className="h-3.5 w-3.5" aria-hidden="true" />
      </IconButton>
      <Dialog
        open={asking}
        title={t("meetings.folders.deleteTitle", { name: folder.name })}
        closeLabel={t("meetings.cancel")}
        onOpenChange={setAsking}
        footer={
          <>
            <Button variant="secondary" onClick={() => setAsking(false)}>
              {t("meetings.cancel")}
            </Button>
            <Button variant="danger" onClick={remove}>
              {t("meetings.folders.delete")}
            </Button>
          </>
        }
      >
        <p className="text-sm text-ink-2">{t("meetings.folders.deleteBody")}</p>
      </Dialog>
    </div>
  );
};
