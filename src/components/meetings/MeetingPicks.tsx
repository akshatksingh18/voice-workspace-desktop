/** What can be done with the meetings picked in the list. */
import React, { useState } from "react";
import { Trash2 } from "lucide-react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { commands, type MeetingFolder, type MeetingSummary } from "@/bindings";
import { Button } from "../ui/Button";
import { Dialog } from "../ui/Dialog";
import { errorText, ok } from "../notes/noteBackend";
import { FolderMenu } from "./FolderMenu";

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
  const [asking, setAsking] = useState(false);
  const count = meetings.length;

  const remove = async () => {
    setAsking(false);
    const gone: number[] = [];
    try {
      for (const { id } of meetings) {
        ok(await commands.deleteMeeting(id));
        gone.push(id);
      }
      toast.success(t("meetings.select.deleted", { count }));
    } catch (error) {
      toast.error(t("meetings.failed", { error: errorText(error) }));
    }
    if (gone.length > 0) onDeleted(gone);
  };

  return (
    <div
      role="group"
      aria-label={t("meetings.select.bar")}
      className="sheet sticky top-2 z-20 flex items-center gap-2 py-1.5 pe-2 ps-4"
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
        onMoved={(folder) =>
          onMoved(
            meetings.map((meeting) => meeting.id),
            folder,
          )
        }
      />
      <Button
        variant="danger-ghost"
        size="sm"
        disabled={count === 0}
        onClick={() => setAsking(true)}
        className="flex items-center gap-1.5"
      >
        <Trash2 className="h-4 w-4" aria-hidden="true" />
        <span>{t("meetings.select.delete")}</span>
      </Button>
      <Button variant="secondary" size="sm" onClick={onDone}>
        {t("meetings.select.done")}
      </Button>
      <Dialog
        open={asking}
        title={t("meetings.select.deleteTitle", { count })}
        closeLabel={t("meetings.cancel")}
        onOpenChange={setAsking}
        footer={
          <>
            <Button variant="secondary" onClick={() => setAsking(false)}>
              {t("meetings.cancel")}
            </Button>
            <Button variant="danger" onClick={remove}>
              {t("meetings.select.delete")}
            </Button>
          </>
        }
      >
        <p className="text-sm text-ink-2">{t("meetings.select.deleteBody")}</p>
      </Dialog>
    </div>
  );
};
