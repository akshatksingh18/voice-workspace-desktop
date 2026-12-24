/** What can be done with the meetings picked in the list. */
import React from "react";
import { Copy, Download, Trash2 } from "lucide-react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { commands, type MeetingFolder, type MeetingSummary } from "@/bindings";
import { Button } from "../ui/Button";
import { copyToClipboard } from "../settings/history/clipboard";
import { errorText, ok } from "../notes/noteBackend";
import { FolderMenu } from "./FolderMenu";
import { failed, trashMeetings } from "./meetingUndo";

export const MeetingPicks: React.FC<{
  meetings: MeetingSummary[];
  folders: MeetingFolder[];
  /** Picks every listed meeting; missing when they all are. */
  onAll?: () => void;
  onMoved: (ids: number[], folder: number | null) => void;
  onDeleted: (ids: number[]) => void;
  onDone: () => void;
}> = ({ meetings, folders, onAll, onMoved, onDeleted, onDone }) => {
  const { t } = useTranslation();
  const count = meetings.length;
  const ids = meetings.map((meeting) => meeting.id);

  const copy = async () => {
    try {
      const text = ok(await commands.getMeetingsText(ids));
      if (await copyToClipboard(text)) {
        toast.success(t("meetings.select.copied", { count }));
      } else {
        toast.error(t("meetings.copyFailed"));
      }
    } catch (error) {
      failed(error);
    }
  };

  const save = async () => {
    try {
      const saved = ok(await commands.exportAllMeetings(null, ids));
      if (saved !== null) {
        toast.success(t("meetings.exportedAll", { count: saved }));
      }
    } catch (error) {
      toast.error(t("meetings.exportAllFailed", { error: errorText(error) }));
    }
  };

  const remove = async () => {
    if (await trashMeetings(ids)) onDeleted(ids);
  };

  return (
    <div
      role="group"
      aria-label={t("meetings.select.bar")}
      className="sheet sticky top-2 z-20 flex flex-wrap items-center gap-x-1 gap-y-1 py-1.5 pe-2 ps-4"
    >
      <span className="flex-1 text-sm tabular-nums" aria-live="polite">
        {t("meetings.select.count", { count })}
      </span>
      {onAll && (
        <Button variant="ghost" size="sm" onClick={onAll}>
          {t("meetings.select.all")}
        </Button>
      )}
      <FolderMenu
        label={t("meetings.select.move")}
        meetings={meetings}
        folders={folders}
        onMoved={(folder) => onMoved(ids, folder)}
      />
      <Button
        variant="ghost"
        size="sm"
        disabled={count === 0}
        onClick={copy}
        className="flex items-center gap-1.5"
      >
        <Copy className="h-4 w-4" aria-hidden="true" />
        <span>{t("meetings.select.copy")}</span>
      </Button>
      <Button
        variant="ghost"
        size="sm"
        disabled={count === 0}
        title={t("meetings.select.exportHint")}
        onClick={save}
        className="flex items-center gap-1.5"
      >
        <Download className="h-4 w-4" aria-hidden="true" />
        <span>{t("meetings.select.export")}</span>
      </Button>
      <Button
        variant="danger-ghost"
        size="sm"
        disabled={count === 0}
        onClick={remove}
        className="flex items-center gap-1.5"
      >
        <Trash2 className="h-4 w-4" aria-hidden="true" />
        <span>{t("meetings.select.delete")}</span>
      </Button>
      <Button variant="secondary" size="sm" onClick={onDone}>
        {t("meetings.select.done")}
      </Button>
    </div>
  );
};
